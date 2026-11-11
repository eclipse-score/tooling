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
Unit build rules for S-CORE projects.

This module provides macros and rules for defining software units
following S-CORE process guidelines. A unit is the smallest testable
software element with associated design, implementation, and tests.
"""

load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")
load("@lobster//:lobster.bzl", "subrule_gtest_report")
load("@rules_cc//cc/common:cc_info.bzl", "CcInfo")
load("@rules_rust//rust:defs.bzl", "rust_common")
load("//bazel/rules/rules_score:providers.bzl", "CcDependencyInfo", "CertifiedScope", "SphinxSourcesInfo", "TestSpecificationInfo", "UnitDesignInfo", "UnitInfo")
load("//cpp/libclang:cpp_parser.bzl", "cpp_parser_action_internal_attrs", "cpp_parser_action_toolchains", "cpp_parser_target_aspects", "has_cpp_parser_inputs", "run_cpp_parser_action")
load(":cc_dependency_aspect.bzl", "cc_dependencies_aspect")
load(":certified_scope.bzl", "package_scope_label")
load(":validation.bzl", "PROFILES", "VALIDATION_ATTRS", "run_validation")
load(":verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")

def _run_implementation_cpp_parser(ctx, impl, output_prefix):
    return run_cpp_parser_action(
        ctx,
        target = impl,
        output_prefix = output_prefix,
        tool = ctx.attr._tool,
        log_level = ctx.attr._log_level[BuildSettingInfo].value,
        # "development" maturity already downgrades validation findings to
        # warnings; extend the same leniency to the parser itself so a
        # broken #include doesn't hard-fail the unit before validation even
        # runs. "release" units default to strict (clang's own error-recovery
        # placeholder types, e.g. an unresolved field type reported as
        # `int`, must not be silently accepted), but can opt in per-unit via
        # `allow_parse_errors` without downgrading maturity everywhere else
        # (validation findings still stay errors).
        allow_parse_errors = ctx.attr.allow_parse_errors or ctx.attr.maturity == "development",
    )

def _target_output_prefix(ctx, target):
    package_name = target.label.package.replace("/", "_")
    target_name = target.label.name.replace("/", "_")
    return "{}_{}_{}".format(ctx.label.name, package_name, target_name)

def _run_validation(ctx, design_class_fbs, implementation_class_fbs):
    return run_validation(
        ctx = ctx,
        validation_cli = ctx.executable._validation_cli,
        profile = PROFILES.UNIT,
        input_bundle = {
            "design_classes": [f.path for f in design_class_fbs],
            "implementation_classes": [f.path for f in implementation_class_fbs],
        },
        inputs = design_class_fbs + implementation_class_fbs,
        mnemonic = "UnitValidate",
        maturity = ctx.attr.maturity,
        log_level = get_log_level(ctx),
    )

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _unit_impl(ctx):
    """Implementation for unit rule.

    Collects unit design artifacts, implementation targets, and tests
    and provides them through the UnitInfo provider.

    Args:
        ctx: Rule context

    Returns:
        List of providers including DefaultInfo and UnitInfo
    """

    # Collect design files from unit_design targets
    design_files = []
    sphinx_design_deps = []
    design_static_fbs = []
    design_dynamic_fbs = []
    for design_target in ctx.attr.unit_design:
        if SphinxSourcesInfo in design_target:
            design_files.append(design_target[SphinxSourcesInfo].srcs)
            sphinx_design_deps.append(design_target[SphinxSourcesInfo].deps)
        if UnitDesignInfo in design_target:
            design_static_fbs.append(design_target[UnitDesignInfo].static)
            design_dynamic_fbs.append(design_target[UnitDesignInfo].dynamic)

    design_depset = depset(transitive = design_files)
    design_static_fbs_depset = depset(transitive = design_static_fbs)
    design_dynamic_fbs_depset = depset(transitive = design_dynamic_fbs)

    # Generate FBS files for implementation targets supported by the libclang parser.
    implementation_class_fbs = []
    collected_dependent_labels = []
    for impl in ctx.attr.implementation:
        if CcDependencyInfo in impl:
            collected_dependent_labels.append(impl[CcDependencyInfo].dependencies)

        if not has_cpp_parser_inputs(impl):
            continue

        output_prefix = _target_output_prefix(ctx, impl)
        parser_outputs = _run_implementation_cpp_parser(ctx, impl, output_prefix)
        implementation_class_fbs.append(parser_outputs.class_fbs)

    # Run each test executable via subrule_gtest_report and collect the XML outputs
    xml_files = []
    test_results = []
    for test_target in ctx.attr.tests:
        unique_name = "{}_gtest_report".format(
            _target_output_prefix(ctx, test_target),
        )
        xml = subrule_gtest_report(
            unique_name,
            test_target.files_to_run.executable,
            test_target.default_runfiles.files,
        )
        xml_files.append(xml)
        test_results.append(struct(test_label = test_target.label, xml = xml))

    tests_depset = depset(xml_files)

    validation_log = _run_validation(
        ctx,
        design_static_fbs_depset.to_list(),
        implementation_class_fbs,
    )

    # Combine all files for DefaultInfo
    all_files = depset(
        xml_files + implementation_class_fbs + [validation_log.file],
        transitive = [design_depset],
    )
    certified_scopes = [impl.label for impl in ctx.attr.implementation]
    certified_scopes.extend([target.label for target in ctx.attr.additional_scope_targets])
    certified_scopes.extend([Label(scope) for scope in ctx.attr.scope_labels])

    return [
        DefaultInfo(files = all_files),
        CertifiedScope(transitive_scopes = depset(certified_scopes)),
        UnitInfo(
            name = ctx.label.name,
            design_name = ctx.attr.design_name or ctx.label.name,
            unit_design = design_depset,
            unit_design_static_fbs = design_static_fbs_depset,
            unit_design_dynamic_fbs = design_dynamic_fbs_depset,
            implementation_class_fbs = depset(implementation_class_fbs),
            implementation_sequence_fbs = depset(),
            implementation = depset(ctx.attr.implementation),
            tests = tests_depset,
            test_results = depset(test_results),
            test_specs = depset([
                struct(reference = reference, spec_json = spec[TestSpecificationInfo].spec_json)
                for spec, reference in ctx.attr.test_specs.items()
            ]),
            dependent_labels = depset([struct(
                unit_label = ctx.label,
                dependencies = depset(transitive = collected_dependent_labels),
            )]),
            validation_log = validation_log,
        ),
        SphinxSourcesInfo(
            srcs = all_files,
            deps = depset(transitive = [all_files] + sphinx_design_deps),
            aux_srcs = depset(),
        ),
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_unit_attrs = {
    "design_name": attr.string(
        default = "",
        doc = "Name matched against the PlantUML component-diagram alias; defaults to name.",
    ),
    "unit_design": attr.label_list(
        default = [],
        providers = [UnitDesignInfo],
        doc = "Unit design artifacts (unit_design targets only)",
    ),
    "implementation": attr.label_list(
        default = [],
        providers = [[CcInfo], [rust_common.crate_info]],
        aspects = [cc_dependencies_aspect] + cpp_parser_target_aspects(),
        doc = "Implementation targets (cc_library, cc_binary, rust_library, rust_binary, etc.).",
    ),
    "additional_scope_targets": attr.label_list(
        default = [],
        providers = [[CcInfo], [rust_common.crate_info]],
        doc = "Exact targets not named in implementation but needed by the unit.",
    ),
    "scope_labels": attr.string_list(
        default = [],
        doc = "Canonical label strings (targets or :__pkg__ / :__subpackages__) certified without becoming dependencies, set by the unit macro.",
    ),
    "tests": attr.label_list(
        default = [],
        cfg = "exec",
        doc = "Test targets that verify the unit (cc_test, py_test, rust_test, etc.). A target may be shared by several units, also across components; its report is built once per unit but traced only once.",
    ),
    "test_specs": attr.label_keyed_string_dict(
        default = {},
        providers = [TestSpecificationInfo],
        doc = "test_specification targets, each mapped to the label as written in the unit macro's test_specs (spelled in the unit's repository). Test cases reference a spec with that spelling via RecordProperty('test-spec', '<label>').",
    ),
    "maturity": attr.string(
        default = "release",
        values = ["release", "development"],
        doc = "Maturity level of the unit. 'release' treats validation findings as errors and requires the implementation to parse without errors; 'development' emits warnings, continues, and tolerates parse errors (see also 'allow_parse_errors').",
    ),
    "allow_parse_errors": attr.bool(
        default = False,
        doc = "Opt in to tolerating parse errors (e.g. an unresolved #include) even for a 'release' maturity unit. 'development' maturity is always lenient regardless of this attr.",
    ),
}

_unit_attrs.update(cpp_parser_action_internal_attrs())
_unit_attrs.update(VALIDATION_ATTRS)
_unit_attrs.update(VERBOSITY_ATTR)

_unit = rule(
    implementation = _unit_impl,
    doc = "Defines a software unit with design, implementation, and tests for S-CORE process compliance",
    subrules = [subrule_gtest_report],
    attrs = _unit_attrs,
    toolchains = cpp_parser_action_toolchains(),
    fragments = ["cpp"],
)

# ============================================================================
# Public Macro
# ============================================================================

def _test_spec_reference(spec):
    """Spell a test_specs entry as an absolute label of the calling repository.

    Test cases reference a test_specification with this spelling. It uses the
    repository names as seen from the unit's BUILD file (e.g. ``//pkg:name`` or
    ``@spec_repo//pkg:name``), so it does not depend on canonical repository
    names, which differ when the SEooC is built as an external dependency.
    """
    if type(spec) == "Label":
        if spec.repo_name == native.repo_name():
            return "//{}:{}".format(spec.package, spec.name)
        return str(spec)
    if spec.startswith("@") or spec.startswith("//"):
        return spec
    return "//{}:{}".format(native.package_name(), spec.removeprefix(":"))

def unit(
        name,
        unit_design,
        implementation,
        tests,
        test_specs = [],
        scope = [],
        additional_scope_targets = [],
        additional_scope_packages = [],
        design_name = None,
        testonly = True,
        **kwargs):
    """Define a software unit following S-CORE process guidelines.

    A unit is the smallest testable software element in the S-CORE process.
    It consists of:
    - Unit design: Design documentation and diagrams
    - Implementation: Source code that realizes the design
    - Tests: Test cases that verify the implementation

    Args:
        name: The name of the unit. Used as the target name.
        unit_design: List of labels to unit_design targets that describe the
            unit's internal structure and behavior.
        implementation: List of labels to Bazel targets representing the actual
            implementation (cc_library, cc_binary, rust_library, rust_binary, etc.).
        scope: Deprecated; use ``additional_scope_targets`` /
            ``additional_scope_packages``. Label strings (exact targets or
            ``//pkg:__pkg__`` / ``//pkg:__subpackages__``) that are certified
            without being resolved as dependencies. Will be removed in the next
            major release.
        additional_scope_targets: Optional list of exact targets needed for the
            unit implementation but not named in ``implementation``; extends,
            does not replace, ``implementation``. They are resolved as
            dependencies of the unit (must exist, be visible to it and provide
            CcInfo or a Rust crate); aliases resolve to their actual target.
        additional_scope_packages: Optional package selectors extending
            ``implementation``, in ``package_group`` ``packages`` syntax:
            ``//pkg`` (one package) or ``//pkg/...`` (package and subpackages);
            ``//`` is the root package, ``//...`` the whole repository.
            Optionally prefixed with ``@repo``.
        tests: List of labels to Bazel test targets (cc_test, rust_test, etc.)
            that verify the unit implementation. A test target may be shared by
            several units, also across components; it is traced only once.
        test_specs: Optional list of labels to test_specification targets. A test
            case references one of them with RecordProperty("test-spec", "<label>")
            instead of Given/When/Then, spelling the label as written here (a
            package-relative ":name" is spelled "//<package>:name").
        design_name: Optional name matched against the PlantUML component-diagram
            alias, decoupled from the Bazel target name (analogous to py_binary's
            `main`). Defaults to name.
        testonly: If true, only testonly targets can depend on this unit. Set to true
            when the unit depends on testonly targets like tests.
        visibility: Bazel visibility specification for the unit target.
        maturity: 'release' (default) or 'development'. 'development' emits validation
            findings as warnings and tolerates implementation parse errors (e.g. an
            unresolved #include); 'release' treats both as hard errors.
        allow_parse_errors: Opt in to tolerating implementation parse errors for a
            'release' maturity unit, without downgrading its validation findings to
            warnings. Default False. Ignored (always lenient) for 'development' maturity.

    Example:
        ```python
        unit(
            name = "kvs_unit1",
            unit_design = [":kvs_unit_design"],
            implementation = [
                "//persistency/kvs:lib1",
                "//persistency/kvs:lib2",
                "//persistency/kvs:lib3",
            ],
            tests = ["//persistency/kvs/tests:score_kvs_component_tests"],
            visibility = ["//visibility:public"],
        )
        ```
    """
    scope_labels = (
        [_canonical_scope_label(entry, "scope", name) for entry in scope] +
        [_canonical_scope_label(package_scope_label(selector), "additional_scope_packages", name) for selector in additional_scope_packages]
    )
    _unit(
        name = name,
        unit_design = unit_design,
        implementation = implementation,
        additional_scope_targets = additional_scope_targets,
        scope_labels = scope_labels,
        tests = tests,
        test_specs = {spec: _test_spec_reference(spec) for spec in test_specs},
        design_name = design_name or "",
        testonly = testonly,
        **kwargs
    )

def _canonical_scope_label(entry, attribute, unit_name):
    """Resolve a scope entry in the calling repository's context to a canonical label string."""
    canonical = str(native.package_relative_label(entry))
    if "[unknown repo" in canonical:
        fail("unit '{}': '{}' entry '{}' refers to a repository that is not visible from this module.".format(unit_name, attribute, entry))
    return canonical
