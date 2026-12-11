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
Shared internal requirements rule for S-CORE projects.

Not intended for direct use. See feature_requirements.bzl,
component_requirements.bzl, and assumed_system_requirements.bzl for the
public-facing macros.
"""

load("@lobster//:lobster.bzl", "subrule_lobster_trlc")
load("@trlc//:trlc.bzl", "TrlcProviderInfo")
load("//bazel/rules/rules_score:providers.bzl", "ArchitecturalDesignInfo", "AssumedSystemRequirementsInfo", "AssumptionsOfUseInfo", "ComponentRequirementsInfo", "FailureModesInfo", "FeatureRequirementsInfo", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "doc_path")
load("//bazel/rules/rules_score/private:docs_rst.bzl", "rst")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "assets_by_path", "docs_tree")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_attr", "maturity_metadata", "tool_flag")
load("//bazel/rules/rules_score/private:requirement_sources.bzl", "assumed_system_srcs")
load("//bazel/rules/rules_score/private:verdict.bzl", "verdict_test")

_DEFAULT_SPEC = Label("//bazel/rules/rules_score/trlc/config:score_requirements_model")

# Distinct RST heading per requirement kind; trlc_rst's own default ("Requirements")
# is identical for every kind, which makes sibling docs (e.g. Assumed System
# Requirements and Assumptions of Use) indistinguishable in the Sphinx sidebar.
REQ_KIND_TITLES = {
    "feature": "Feature Requirements",
    "component": "Component Requirements",
    "assumed_system": "Assumed System Requirements",
    "aou": "Assumptions of Use",
}

_REQ_KIND_MACROS = {
    "feature": "feature_requirements",
    "component": "component_requirements",
    "assumed_system": "assumed_system_requirements",
    "aou": "assumptions_of_use",
    "failure_mode": "failure_modes",
}

# The ASIL-coverage check needs all requirement levels in one run, so only dependable_element runs it.
_TRLC_CHECKS = [
    "trlc_checks.version_pin_check",
]

_DOCS_KINDS = {
    "aou": "assumptions_of_use",
    "assumed_system": "assumed_system_requirements",
    "component": "component_requirements",
    "failure_mode": "failure_modes",
    "feature": "feature_requirements",
}

def _image_path(ctx, image):
    """Path of an image beside the rendered page: package-relative, else its file name."""
    short_path = image.short_path
    if ctx.label.workspace_name:
        short_path = short_path.removeprefix("../{}/".format(ctx.label.workspace_name))
    prefix = ctx.label.package + "/"
    return short_path.removeprefix(prefix) if short_path.startswith(prefix) else image.basename

def _page_with_maturity(ctx, fragment):
    """Returns the page that declares the maturity and includes the rendered page `fragment`."""
    page = ctx.actions.declare_file("{0}_page/{0}.rst".format(ctx.label.name))
    ctx.actions.write(
        output = page,
        content = rst.page(None, [rst.include(fragment)], maturity_metadata(ctx.attr.maturity)),
    )
    return page

def requirements_docs(ctx, rendered, upstream = []):
    """Documentation of a requirements target: the rendered page and its images.

    Args:
        ctx: Rule context with the attributes `req_kind`, `image_srcs` and optionally `maturity`.
        rendered: The rendered RST File, or None.
        upstream: `SphinxSourcesInfo` of the requirements this target depends on.

    Returns:
        Result of `docs_tree()`.
    """
    kind = _DOCS_KINDS[ctx.attr.req_kind]
    assets = [(_image_path(ctx, image), image) for image in ctx.files.image_srcs]
    entries = []
    if rendered:
        if hasattr(ctx.attr, "maturity"):
            # ".inc" keeps Sphinx from building the rendered page as a page of its own.
            fragment = ctx.label.name + ".rst.inc"
            assets.append((fragment, rendered))
            assets.append((ctx.label.name + ".rst", _page_with_maturity(ctx, fragment)))
        else:
            assets.append((ctx.label.name + ".rst", rendered))
        entries.append(doc_path(kind, ctx.label, ctx.label.name))
    return docs_tree(ctx, kind, assets = assets_by_path(ctx.label, assets), entries = entries, upstream = upstream)

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _requirements_impl(ctx):
    """Shared implementation for all requirement kinds.


    Args:
        ctx: Rule context.

    Returns:
        [DefaultInfo, TrlcProviderInfo, <kind>RequirementsInfo, SphinxSourcesInfo]
    """

    # -------------------------------------------------------------------------
    # Split srcs: targets providing TrlcProviderInfo are dependencies, anything
    # else contributes its files as own TRLC sources.
    # -------------------------------------------------------------------------
    own_srcs = []
    deps = list(ctx.attr.deps)
    for src in ctx.attr.srcs:
        if TrlcProviderInfo in src:
            deps.append(src)
        else:
            own_srcs.extend(src.files.to_list())

    # -------------------------------------------------------------------------
    # Assemble TrlcProviderInfo
    # -------------------------------------------------------------------------
    transitive_spec = []
    transitive_reqs = []
    for dep in deps:
        if ctx.attr.req_kind == "aou" and AssumptionsOfUseInfo in dep:
            fail("{}: deps must not hold the assumptions_of_use target {}; its AoUs would be extracted as own AoUs".format(ctx.label, dep.label))
        trlc_info = dep[TrlcProviderInfo]
        transitive_spec.append(trlc_info.spec)
        transitive_reqs.append(trlc_info.reqs)
        transitive_reqs.append(trlc_info.deps)

    own_spec_files = depset(transitive = [t[DefaultInfo].files for t in ctx.attr.spec])
    spec_depset = depset(transitive = [own_spec_files] + transitive_spec)
    deps_depset = depset(transitive = transitive_reqs)

    # Keep TRLC files as default outputs for downstream consumers.
    all_trlc_files = depset(own_srcs, transitive = [spec_depset, deps_depset])
    trlc_files = all_trlc_files.to_list()

    # -------------------------------------------------------------------------
    # Render TRLC → RST for Sphinx documentation.
    # --source-files: own .trlc/.trlc.md files — rendered AND registered for parsing.
    # --dep-files:    spec .rsl + transitive .trlc deps — parsed but not rendered.
    # -------------------------------------------------------------------------
    # Failure modes are rendered as part of the safety analysis page.
    rendered_file = None
    if ctx.attr.req_kind != "failure_mode":
        rendered_file = ctx.actions.declare_file("{}.rst".format(ctx.attr.name))
        dep_files_depset = depset(transitive = [spec_depset, deps_depset])

        render_args = ctx.actions.args()
        render_args.add("--output", rendered_file.path)
        render_args.add("--title", REQ_KIND_TITLES[ctx.attr.req_kind])
        render_args.add_all("--source-files", own_srcs)
        render_args.add_all("--dep-files", dep_files_depset)

        ctx.actions.run(
            inputs = all_trlc_files,
            outputs = [rendered_file],
            executable = ctx.executable._renderer,
            arguments = [render_args],
            progress_message = "Rendering TRLC to RST for %s" % ctx.label,
            mnemonic = "TrlcToRst",
        )

    # -------------------------------------------------------------------------
    # Lobster traceability extraction.
    # -------------------------------------------------------------------------
    lobster_file, _ = subrule_lobster_trlc(trlc_files, ctx.file.lobster_config)

    # -------------------------------------------------------------------------
    # Build the kind-specific domain provider.
    # -------------------------------------------------------------------------
    if ctx.attr.req_kind == "feature":
        req_provider = FeatureRequirementsInfo(
            srcs = depset([lobster_file]),
            assumed_system_srcs = assumed_system_srcs(deps),
            name = ctx.label.name,
        )
    elif ctx.attr.req_kind == "component":
        req_provider = ComponentRequirementsInfo(
            srcs = depset([lobster_file]),
            name = ctx.label.name,
        )
    elif ctx.attr.req_kind == "aou":
        req_provider = AssumptionsOfUseInfo(
            aou_lobster = depset([lobster_file]),
            name = ctx.label.name,
        )
    elif ctx.attr.req_kind == "failure_mode":
        req_provider = FailureModesInfo(
            srcs = depset([lobster_file]),
            name = ctx.label.name,
            public_api_lobster_files = depset(transitive = [
                dep[ArchitecturalDesignInfo].public_api_lobster_files
                for dep in deps
                if ArchitecturalDesignInfo in dep
            ] + [
                getattr(dep[FailureModesInfo], "public_api_lobster_files", depset())
                for dep in deps
                if FailureModesInfo in dep
            ]),
        )
    else:  # assumed_system
        req_provider = AssumedSystemRequirementsInfo(
            srcs = depset([lobster_file]),
            name = ctx.label.name,
        )

    docs = requirements_docs(
        ctx,
        rendered_file,
        upstream = [dep[SphinxSourcesInfo] for dep in deps if SphinxSourcesInfo in dep],
    )

    verdict = verdict_test(
        ctx,
        steps = [struct(
            tool = ctx.attr._trlc_check_runner,
            args = ["--verify"] +
                   [arg for check in _TRLC_CHECKS for arg in ("--check", check)] +
                   tool_flag(ctx.attr.maturity, "--warn-only") +
                   [f.short_path for f in trlc_files],
            forward_args = True,
        )],
        inputs = trlc_files,
    )

    return [
        DefaultInfo(
            executable = verdict.executable,
            files = all_trlc_files,
            runfiles = verdict.runfiles,
        ),
        TrlcProviderInfo(
            spec = spec_depset,
            reqs = depset(own_srcs),
            deps = deps_depset,
        ),
        req_provider,
        docs.info,
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_score_requirements_test = rule(
    implementation = _requirements_impl,
    doc = """Shared internal test rule for all S-CORE requirement kinds.

    Accepts raw .trlc or .trlc.md source files (or targets generating them) and
    emits TrlcProviderInfo so that downstream requirement targets can list this
    target in their deps directly, without needing an intermediate
    trlc_requirements wrapper. The test runs trlc --verify and the version-pin
    check. Development maturity warns on version-pin findings; TRLC errors
    remain fatal.
    """,
    attrs = {
        "srcs": attr.label_list(
            allow_files = [".trlc", ".trlc.md"],
            mandatory = True,
            doc = "TRLC source files containing requirement records, or targets generating them. Targets providing TrlcProviderInfo are treated as deps.",
        ),
        "deps": attr.label_list(
            providers = [TrlcProviderInfo],
            default = [],
            doc = "Other requirement targets whose TRLC records are needed for cross-reference parsing.",
        ),
        "req_kind": attr.string(
            values = ["feature", "component", "assumed_system", "aou", "failure_mode"],
            mandatory = True,
            doc = "Kind of requirements; determines which domain provider is emitted.",
        ),
        "lobster_config": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "Lobster YAML configuration file for traceability extraction.",
        ),
        "spec": attr.label_list(
            default = [_DEFAULT_SPEC],
            doc = "TRLC specification targets providing the RSL files that define the requirement types. The S-CORE requirements model is always included; this adds zero or more additional spec targets on top of it.",
        ),
        "image_srcs": attr.label_list(
            allow_files = [".svg", ".png", ".puml"],
            default = [],
            doc = "Image and diagram files (.svg, .png, or .puml) to stage next to the rendered RST.",
        ),
        "maturity": maturity_attr(
            doc = "Maturity level. 'release' (default) fails on version-pin findings; 'development' reports them as warnings. TRLC errors remain fatal.",
        ),
        "_renderer": attr.label(
            default = Label("@trlc//tools/trlc_rst:trlc_rst"),
            executable = True,
            cfg = "exec",
            doc = "TRLC-to-RST renderer tool.",
        ),
        "_trlc_check_runner": attr.label(
            default = Label("//bazel/rules/rules_score:trlc_check_runner"),
            executable = True,
            cfg = config.exec(exec_group = "test"),
            doc = "TRLC verifier with the version-pin check.",
        ),
    },
    subrules = [subrule_lobster_trlc],
    test = True,
)

def score_requirements_test(
        name,
        srcs,
        req_kind,
        lobster_config,
        deps = [],
        spec = [],
        image_srcs = [],
        maturity = "release",
        testonly = None,
        **kwargs):
    """Create a requirement test and a deprecated compatibility suite.

    Args:
        name: Name of the requirement target and compatibility suite.
        srcs: Raw TRLC files, targets producing TRLC files,
            and/or targets providing TrlcProviderInfo (treated as deps).
        req_kind: Requirement kind used to select the provider and checks.
        lobster_config: Lobster configuration used for traceability extraction.
        deps: Requirement targets needed for cross-reference parsing.
        spec: Additional TRLC specification target(s) (single label or list)
            to merge in on top of the S-CORE requirements model, which is
            always included automatically -- do not re-list it here.
        image_srcs: Images referenced by requirement documentation.
        maturity: Maturity policy controlling finding severity.
        testonly: Deprecated compatibility argument; targets are always test-only.
        **kwargs: Additional common Bazel attributes forwarded to the test rule.
    """
    if testonly != None:
        # Keep the deprecated argument warning visible to callers.
        # buildifier: disable=print
        print("{}(testonly = ...) on //{}:{} is deprecated; targets are always testonly. Remove the argument; it will be removed in 4.0.0.".format(
            _REQ_KIND_MACROS[req_kind],
            native.package_name(),
            name,
        ))

    extra_spec = spec if type(spec) == type([]) else [spec]
    merged_spec = [_DEFAULT_SPEC] + [s for s in extra_spec if s != _DEFAULT_SPEC]

    _score_requirements_test(
        name = name,
        srcs = srcs,
        deps = deps,
        req_kind = req_kind,
        lobster_config = lobster_config,
        spec = merged_spec,
        image_srcs = image_srcs,
        maturity = maturity,
        **kwargs
    )

    suite_kwargs = {
        key: kwargs[key]
        for key in ("visibility", "compatible_with", "restricted_to", "target_compatible_with")
        if key in kwargs
    }
    tags = kwargs.get("tags", [])
    suite_kwargs["tags"] = tags if "manual" in tags else tags + ["manual"]
    native.test_suite(
        name = name + "_test",
        tests = [":" + name],
        testonly = True,
        deprecation = "Use :{} instead; this target will be removed in 4.0.0.".format(name),
        **suite_kwargs
    )
