# *******************************************************************************
# Copyright (c) 2025 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache License Version 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0
#
# SPDX-License-Identifier: Apache-2.0
# *******************************************************************************

"""
Architectural Design build rules for S-CORE projects.

This module provides macros and rules for defining architectural design
documentation following S-CORE process guidelines. Architectural design
documents describe the software architecture including static and dynamic views.

The rule automatically invokes the PlantUML parser on .puml files
to produce FlatBuffers binary representations of the parsed diagrams. The
class diagrams of the `public_api` view also yield a `public_api.trlc` of
`ScoreReq.ApiMethod` records (one per public method name, with overload signatures,
and one per free function), which `FailureMode.interface` references.
"""

load("@lobster//:lobster.bzl", "subrule_lobster_trlc")
load("@trlc//:trlc.bzl", "TrlcProviderInfo")
load("//bazel/rules/rules_score:providers.bzl", "ArchitecturalDesignInfo")
load("//bazel/rules/rules_score/private:diagram_svgs.bzl", "DIAGRAM_RENDER_ATTRS", "draw_diagrams")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "doc_path")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "assets_by_path", "docs_tree", "page_of")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "LOBSTER_RELOCATE_ATTR", "relocate_lobster")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_attr", "maturity_metadata")
load("//bazel/rules/rules_score/private:puml_parser.bzl", "disambiguated_stems", "run_puml_parser")
load("//bazel/rules/rules_score/private:puml_utils.bzl", "file_repo", "module_collision_errors", "plan_view_layout", "relative_source_path", "reserved_directory_error", "view_navigation")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:validation.bzl", "PROFILES", "VALIDATION_TEST_ATTRS", "run_validation_test")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")
load("//bazel/rules/rules_score/private:views.bzl", "ARCH_VIEWS", "ARCH_VIEW_CARDS")

# ============================================================================
# Private Rule Implementation
# ============================================================================

# Views passed as `--diagram-type` to `puml_cli`; every other view autodetects.
# `public_api` is class diagrams only: the API records come from them.
_VIEW_DIAGRAM_TYPES = {
    "public_api": "class",
    "static": "component",
}

def _validation_test(ctx, component_fbs_files, sequence_fbs_files, public_api_fbs_files, internal_api_fbs_files, api_trlc):
    """Create the architectural-design verdict test.

    Runs the validation CLI and, with public API diagrams, `trlc --verify` on
    the generated `public_api.trlc`.

    Args:
        ctx: Rule context
        component_fbs_files: Component-diagram FlatBuffer files generated from this target's static inputs.
        sequence_fbs_files: Sequence-diagram FlatBuffer files generated from this target's dynamic inputs.
        public_api_fbs_files: List of public-API FlatBuffer files generated from this target's public_api inputs.
        internal_api_fbs_files: List of internal-API FlatBuffer files generated from this target's internal_api inputs.
        api_trlc: Generated `public_api.trlc` File, or None without public API diagrams.
    Returns:
        Struct with executable and runfiles fields.
    """
    trlc_files = []
    trlc_steps = []
    if api_trlc:
        trlc_files = ctx.files._spec + [api_trlc]
        trlc_steps = [struct(
            tool = ctx.attr._trlc_check_runner,
            args = ["--verify"] + [f.short_path for f in trlc_files],
        )]

    return run_validation_test(
        ctx = ctx,
        profile = PROFILES.ARCHITECTURAL_DESIGN,
        input_bundle = {
            "component_diagrams": [f.short_path for f in component_fbs_files],
            "sequence_diagrams": [f.short_path for f in sequence_fbs_files],
            "public_api_diagrams": [f.short_path for f in public_api_fbs_files],
            "internal_api_diagrams": [f.short_path for f in internal_api_fbs_files],
        },
        inputs = component_fbs_files + sequence_fbs_files + public_api_fbs_files + internal_api_fbs_files + trlc_files,
        maturity = ctx.attr.maturity,
        log_level = get_log_level(ctx),
        extra_steps = trlc_steps,
    )

def _split_fragments(view_files_by_name):
    """Splits `.iuml` include fragments off the files of all views.

    Args:
        view_files_by_name: Dict of view name to its List of File objects.

    Returns:
        Struct with `views` (Dict of view name to its files without
        fragments) and `fragments` (List of the `.iuml` File objects of all
        views, each once).
    """
    views = {}
    fragments = {}
    for view_name, files in view_files_by_name.items():
        views[view_name] = [f for f in files if f.extension != "iuml"]
        for f in files:
            if f.extension == "iuml":
                fragments[f.path] = f
    return struct(views = views, fragments = fragments.values())

def _fragment_error(ctx, f):
    """Why `.iuml` fragment `f` cannot be included by this target, or None.

    Args:
        ctx: Rule context.
        f: `.iuml` File object of a view.

    Returns:
        Human-readable message, or None when `f` is usable.
    """
    if not f.is_source:
        return "'{}' is generated; .iuml fragments must be source files, as the `!include` path of a diagram cannot name a generated file".format(f.short_path)
    if _outside_package(ctx, f):
        return "'{}' lives outside package '{}'; .iuml fragments must live in the package of the target, or below it, so their `!include` paths resolve when the docs are staged".format(f.short_path, ctx.label.package)
    return reserved_directory_error(f, ctx.label.package, ctx.label.repo_name)

def _outside_package(ctx, f):
    """Whether `f`, of the target's repository, is not in its package or below it.

    Files of other repositories stage at their repository-relative path, so
    their package does not matter.
    """
    if file_repo(f) != ctx.label.repo_name:
        return False
    package = ctx.label.package
    owner_package = f.owner.package
    return bool(package) and owner_package != package and not owner_package.startswith(package + "/")

def _diagram_error(ctx, f):
    """Why diagram `f` cannot `!include` fragments of this target, or None.

    Staging keeps the package-relative path of a fragment and the full path of
    a diagram outside the package, so their relative `!include` path would
    no longer resolve.

    Args:
        ctx: Rule context.
        f: `.puml` File object of a view that has fragments.

    Returns:
        Human-readable message, or None when `f` is usable.
    """
    if _outside_package(ctx, f):
        return "'{}' lives outside package '{}'; with `.iuml` fragments in the target, every diagram must live in the package of the target, or below it, so `!include` paths resolve when the docs are staged".format(f.short_path, ctx.label.package)
    return None

def _plan_include_staging(ctx, include_files):
    """Plan where the `.iuml` fragments stage inside one view's tree.

    A diagram's `!include` path is relative to its own directory, so each
    fragment stages at the path its diagrams use (see `relative_source_path`).

    Args:
        ctx: Rule context.
        include_files: List of `.iuml` File objects of all views.

    Returns:
        List of (File, relative_path) tuples.
    """
    return [(f, relative_source_path(f, ctx.label.package, ctx.label.repo_name)) for f in include_files]

def _architectural_design_impl(ctx):
    """Implementation for architectural_design rule.

    Collects architectural design artifacts including static, dynamic, public
    API, and internal API diagrams, runs the PlantUML parser on .puml files to
    generate FlatBuffers binaries, and provides them through the
    ArchitecturalDesignInfo provider. The class diagrams of the public API
    view also yield the `ApiMethod` records, provided as TrlcProviderInfo.
    The `sarif` output group holds the SARIF findings of each view's parser
    action, `score_svg` the diagrams drawn without links, which are also staged
    beside their `.puml`.

    The `static` view accepts component diagrams only and the `public_api` view
    class diagrams only (the parser fails the action otherwise); the other
    views are auto-detected. The diagram type (component, class, sequence) is
    encoded in the FlatBuffers binary via its schema root_type.

    Args:
        ctx: Rule context

    Returns:
        List of providers including DefaultInfo, OutputGroupInfo, ArchitecturalDesignInfo, TrlcProviderInfo, SphinxSourcesInfo
    """

    # `.iuml` files of any view are include fragments, not diagrams: every
    # view's parser action and docs tree gets all of them.
    split = _split_fragments({view_name: getattr(ctx.files, view_name) for view_name, _ in ARCH_VIEWS})
    include_files = split.fragments

    # All diagrams of this target share one flat fbs namespace
    # (keyed by ctx.label.name), so stems must be disambiguated across all
    # four views together, not per-view.
    stems = disambiguated_stems(
        ctx,
        split.views["static"] + split.views["dynamic"] + split.views["public_api"] + split.views["internal_api"],
    )

    api_package = ctx.attr.package
    has_api_diagrams = any([f.extension == "puml" for f in ctx.files.public_api])
    if has_api_diagrams and not api_package:
        fail("{}: `package` is required with `public_api` diagrams; failure mode files import it".format(ctx.label))
    if api_package and not has_api_diagrams:
        fail("{}: `package` is only used with `public_api` .puml diagrams".format(ctx.label))

    for f in include_files:
        error = _fragment_error(ctx, f)
        if error:
            fail("{}: {}".format(ctx.label, error))

    view_fbs = {}
    root_index_paths = {}
    docs_pages = {}
    docs_assets = []
    sarif_files = []
    score_svgs = []
    api_trlc = None

    for view_name, root_title in ARCH_VIEWS:
        view_files = split.views[view_name]

        # One `puml_cli` action per view: its diagrams resolve as one group, so
        # `static` may split a decomposition across an overview and detail files.
        is_public_api = view_name == "public_api"
        parsed = run_puml_parser(
            ctx,
            view_files,
            stems,
            view_name,
            diagram_type = _VIEW_DIAGRAM_TYPES.get(view_name),
            public_api_package = api_package if is_public_api else None,
            progress_label = "{} ({})".format(ctx.label, view_name),
            include_files = include_files,
        )
        view_fbs[view_name] = parsed.fbs
        if parsed.sarif:
            sarif_files.append(parsed.sarif)
        if is_public_api:
            api_trlc = parsed.public_api

        # Reconcile generated wrappers/indexes against any hand-authored
        # rst/md pages before staging anything -- see plan_view_layout for
        # the compose/override rules.
        plan = plan_view_layout(view_files, ctx.label.package, ctx.label.repo_name)
        errors = plan.errors + module_collision_errors(view_files + include_files, ctx.label.repo_name)
        if errors:
            fail("architectural_design {} view '{}': {}".format(ctx.label, view_name, "; ".join(errors)))

        # Fragments stage beside the diagrams, so their `!include` paths
        # resolve when Sphinx renders them. They get no wrapper or navigation.
        staged = plan.staged
        if include_files and any([f.extension == "puml" for f in view_files]):
            for f in view_files:
                error = _diagram_error(ctx, f) if f.extension == "puml" else None
                if error:
                    fail("architectural_design {} view '{}': {}".format(ctx.label, view_name, error))
            staged = plan.staged + _plan_include_staging(ctx, include_files)

        # Sources and generated pages share the directory of their view, so
        # `.. uml::`, `.. include::` and toctree references between them resolve.
        docs_assets.extend([("{}/{}".format(view_name, path), source_file) for source_file, path in staged])
        rendered = draw_diagrams(ctx, view_name, staged, maturity = ctx.attr.maturity)
        if rendered.sarif:
            sarif_files.append(rendered.sarif)
        for path, svg in rendered.drawn:
            docs_assets.append(("{}/{}".format(view_name, path), svg))
            score_svgs.append(svg)
        icon, summary = ARCH_VIEW_CARDS[view_name]
        navigation = view_navigation(plan, root_title, maturity_metadata(ctx.attr.maturity), icon, summary)
        for path, content in navigation.pages.items():
            docs_pages["{}/{}".format(view_name, path)] = content
        root_index_paths[view_name] = "{}/{}".format(view_name, navigation.root_index) if navigation.root_index else None

    # Only each view's root index is a toctree entry; the other pages are
    # reached through its nested toctrees.
    docs = docs_tree(
        ctx,
        "architectural_design",
        pages = docs_pages,
        assets = assets_by_path(ctx.label, docs_assets),
        entries = [
            doc_path("architectural_design", ctx.label, page_of(path))
            for path in root_index_paths.values()
            if path
        ],
    )
    view_root_indexes = {
        view_name: docs.outputs[path] if path else None
        for view_name, path in root_index_paths.items()
    }

    static_fbs = depset(view_fbs["static"])
    dynamic_fbs = depset(view_fbs["dynamic"])
    public_api_fbs = depset(view_fbs["public_api"])
    internal_api_fbs = depset(view_fbs["internal_api"])

    # `ApiMethod` traceability exists only with public API diagrams.
    public_api_lobster = []
    if api_trlc:
        api_trlc_files = [api_trlc] + ctx.files._spec
        api_lobster = relocate_lobster(
            ctx,
            subrule_lobster_trlc(api_trlc_files, ctx.file._api_methods_lobster_config)[0],
            api_trlc,
            api_trlc_files,
            "{}/public_api.lobster".format(ctx.label.name),
        )
        public_api_lobster = [api_lobster]

    validation_test = _validation_test(
        ctx,
        view_fbs["static"],
        view_fbs["dynamic"],
        view_fbs["public_api"],
        view_fbs["internal_api"],
        api_trlc,
    )

    return [
        # The default output is the verdict; documentation and lobster evidence
        # reach the dependable element through the providers below.
        DefaultInfo(
            executable = validation_test.executable,
            runfiles = validation_test.runfiles,
        ),
        OutputGroupInfo(sarif = depset(sarif_files), score_svg = depset(score_svgs)),
        ArchitecturalDesignInfo(
            static = static_fbs,
            dynamic = dynamic_fbs,
            public_api = public_api_fbs,
            internal_api = internal_api_fbs,
            view_root_indexes = view_root_indexes,
            name = ctx.label.name,
            maturity = ctx.attr.maturity,
            public_api_lobster_files = depset(public_api_lobster),
            validation_logs = [],
        ),
        # Lets `failure_modes` resolve `<package>.<ApiMethod>`.
        TrlcProviderInfo(
            spec = depset(ctx.files._spec),
            reqs = depset([api_trlc] if api_trlc else []),
            deps = depset(),
        ),
        docs.info,
    ]

# ============================================================================
# Rule Definition
# ============================================================================

# `.iuml` files are include fragments; see `_split_fragments`.
_VIEW_FILE_TYPES = [".puml", ".iuml", ".svg", ".rst", ".md"]

_FRAGMENT_DOC = " `.iuml` files are include fragments that `!include` directives of any view may name."

def _architectural_design_attrs():
    attrs = {
        "static": attr.label_list(
            allow_files = _VIEW_FILE_TYPES,
            mandatory = False,
            doc = "Static architecture diagrams -- component/package diagrams only " +
                  "(see unit_design's static attribute for class diagrams)." + _FRAGMENT_DOC,
        ),
        "dynamic": attr.label_list(
            allow_files = _VIEW_FILE_TYPES,
            mandatory = False,
            doc = "Dynamic architecture diagrams (sequence diagrams, activity diagrams, etc.)." + _FRAGMENT_DOC,
        ),
        "public_api": attr.label_list(
            allow_files = _VIEW_FILE_TYPES,
            mandatory = False,
            doc = "Public API class diagrams (.puml; the .svg/.rst/.md pages are staged as documentation). " +
                  "The diagrams yield the ScoreReq.ApiMethod records " +
                  "(one per public method name, retaining overload signatures, and one " +
                  "per free function) that FailureMode.interface references; " +
                  "their lobster items are exposed via public_api_lobster_files, " +
                  "enabling failure-mode-to-interface traceability at the " +
                  "dependable element level." + _FRAGMENT_DOC,
        ),
        "internal_api": attr.label_list(
            allow_files = _VIEW_FILE_TYPES,
            mandatory = False,
            doc = "Internal API diagrams (class diagrams). " +
                  "Classified separately so their FlatBuffers outputs are exposed via " +
                  "ArchitecturalDesignInfo.internal_api for downstream validation." + _FRAGMENT_DOC,
        ),
        "maturity": maturity_attr(
            doc = "Maturity level of the architectural design. 'release' fails `bazel test` on validation findings; 'development' emits warnings and passes. TRLC errors in the generated API records remain fatal.",
        ),
        "package": attr.string(
            default = "",
            doc = "TRLC package of the generated public_api.trlc (the ApiMethod records). " +
                  "Required with `public_api` diagrams; failure mode files `import` it.",
        ),
        "_spec": attr.label_list(
            allow_files = [".rsl", ".trlc"],
            default = [Label("//bazel/rules/rules_score/trlc/config:score_requirements_model")],
            doc = "S-CORE requirements model (.rsl) defining ApiMethod.",
        ),
        "_trlc_check_runner": attr.label(
            default = Label("//bazel/rules/rules_score:trlc_check_runner"),
            executable = True,
            cfg = config.exec(exec_group = "test"),
            doc = "TRLC verifier for the generated public_api.trlc.",
        ),
        "_puml_parser": attr.label(
            default = Label("@score_tooling//plantuml/parser:parser"),
            executable = True,
            cfg = "exec",
            doc = "PlantUML parser tool that generates FlatBuffers/ApiMethod TRLC files from .puml files",
        ),
        "_api_methods_lobster_config": attr.label(
            default = Label("//bazel/rules/rules_score/lobster/config:api_methods_config"),
            allow_single_file = True,
            doc = "lobster-trlc YAML config for ApiMethod records.",
        ),
    }
    attrs.update(VALIDATION_TEST_ATTRS)
    attrs.update(VERBOSITY_ATTR)
    attrs.update(LOBSTER_RELOCATE_ATTR)
    attrs.update(DIAGRAM_RENDER_ATTRS)
    return attrs

_architectural_design_test = rule(
    implementation = _architectural_design_impl,
    doc = "Collects architectural design documents and diagrams for S-CORE process compliance. " +
          "Automatically parses PlantUML files to produce FlatBuffers binary representations. " +
          "`bazel test` runs the architectural-design validation.",
    attrs = _architectural_design_attrs(),
    subrules = [subrule_lobster_trlc],
    test = True,
)

# ============================================================================
# Public Macro
# ============================================================================

def architectural_design(
        name,
        static = [],
        dynamic = [],
        public_api = [],
        internal_api = [],
        maturity = "release",
        package = None,
        testonly = None,
        **kwargs):
    """Define architectural design following S-CORE process guidelines.

    Architectural design documents describe the software architecture of a
    component: static views (component/package diagrams) and dynamic
    views (sequence/activity/state diagrams), plus public/internal API
    diagrams. Each view's diagrams are auto-wrapped into a generated,
    directory-matching navigation tree; hand-authored index/`<stem>` pages
    compose with or override that generated navigation. See
    {doc}`/user_guide/architecture/diagram_pages`.

    A `.iuml` file in any view is an include fragment, not a diagram:
    `!include` directives of the diagrams of any view may name it. It is
    neither parsed on its own nor documented, needs no `@startuml`, and must
    be a source file in the package of the target or below it, as must every
    `.puml` of a view that holds fragments. A directive's
    path is relative to the directory of the file holding it, as in PlantUML.
    Errors inside a fragment are reported at its own file and line.

    Generated targets: `<name>` is a test target providing `ArchitecturalDesignInfo`.
    `bazel test //pkg:<name>` runs the validation and, with `public_api`,
    `trlc --verify` on the generated API records; `bazel build` builds the
    verdict and its inputs only, documentation and lobster evidence reach the
    dependable element through providers. With `public_api`, the manual test
    suite `<name>_public_api_trlc_test` is a deprecated alias of `<name>`,
    removed in 4.0.0.

    Example:

    ```starlark
    architectural_design(
        name = "my_arch",
        static = ["component_diagram.puml", "component_overview.svg"],
        dynamic = ["sequence_diagram.puml"] + glob(["dynamic_design/subdiagrams/*.iuml"]),
        public_api = ["public_api.puml"],
        internal_api = ["internal_api.puml"],
        package = "MyPkg_api",
    )
    ```

    Args:
        name: {type}`str` The name of the architectural design target. Used as the base
            name for all generated targets.
        static: {type}`list[label]` Optional list of labels to design files (.puml,
            .iuml, .svg) or documentation files (.rst, .md) containing static
            architecture views -- component diagrams or package diagrams as
            defined in the S-CORE process. Component diagrams only: class
            diagrams belong in the elaborating unit's own
            unit_design(static=[...]) instead (see unit_design.bzl), never
            here. All `static` files resolve together as one group: a
            top-level element with a body in one file is reparented onto the
            nested declaration it matches in another file.
        dynamic: {type}`list[label]` Optional list of labels to design files (.puml,
            .iuml, .svg) or documentation files (.rst, .md) containing dynamic
            architecture views such as sequence diagrams, activity diagrams,
            or state diagrams as defined in the S-CORE process.
        public_api: {type}`list[label]` Optional list of .puml class diagrams describing the public
            interface of this element, classified separately from the other
            views: the diagrams yield the
            ScoreReq.ApiMethod records (one per public method name, retaining
            every distinct overload signature, and one per free function) that FailureMode.interface
            references, and their lobster items are exposed via
            public_api_lobster_files, enabling failure-mode-to-interface
            traceability at the dependable element level. A `failure_modes`
            target lists this target in its `deps` to resolve the records.
            Constructors and destructors get records; attributes, enums,
            typedefs and non-public members do not. Reports locate records in
            the generated `public_api.trlc`, not the source diagram.
        internal_api: {type}`list[label]` Optional list of .puml files describing internal
            interfaces of this element. These are parsed identically to
            static/dynamic diagrams but classified separately so their
            FlatBuffers outputs are exposed via ArchitecturalDesignInfo.
            internal_api for downstream validation.
        maturity: {type}`str` Maturity level of the architectural design.
            "release" (default) fails `bazel test //pkg:<name>` on validation
            findings; "development" reports them as warnings and passes. TRLC
            errors in the generated API records fail in both.
        package: {type}`str | None` TRLC package of the generated `public_api.trlc`;
            required with `public_api` diagrams. Failure mode files
            `import` it.
        testonly: {type}`bool | None` Deprecated, removed in 4.0.0. Architectural design targets
            are always testonly; omit this argument.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    if testonly != None:
        # Keep the deprecated argument warning visible to callers.
        # buildifier: disable=print
        print("architectural_design(testonly = ...) is deprecated; architectural_design targets are always testonly. Remove the argument; it will be removed in 4.0.0.")

    if package != None:
        kwargs["package"] = package
    _architectural_design_test(
        name = name,
        static = static,
        dynamic = dynamic,
        public_api = public_api,
        internal_api = internal_api,
        maturity = maturity,
        **kwargs
    )
    if public_api:
        suite_kwargs = {
            attr: kwargs[attr]
            for attr in ("visibility", "compatible_with", "restricted_to", "target_compatible_with")
            if attr in kwargs
        }
        tags = kwargs["tags"]
        suite_kwargs["tags"] = tags if "manual" in tags else tags + ["manual"]
        native.test_suite(
            name = name + "_public_api_trlc_test",
            tests = [":" + name],
            testonly = True,
            deprecation = "Use :{} instead; this target will be removed in 4.0.0.".format(name),
            **suite_kwargs
        )
