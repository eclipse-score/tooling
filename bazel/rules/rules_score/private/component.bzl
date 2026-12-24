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
Component build rules for S-CORE projects.

This module provides macros and rules for defining software components
following S-CORE process guidelines. A component consists of multiple units
with associated requirements and tests.
"""

load("@lobster//:lobster.bzl", "subrule_gtest_report", "subrule_lobster_gtest")
load("//bazel/rules/rules_score:providers.bzl", "AssumedSystemRequirementsInfo", "CertifiedScope", "ComponentInfo", "ComponentRequirementsInfo", "ComponentTestCaseCoverageInfo", "FeatureRequirementsInfo", "SphinxSourcesInfo", "TestSpecificationInfo", "UnitInfo")
load("//bazel/rules/rules_score/private:component_docs.bzl", "component_docs")
load("//bazel/rules/rules_score/private:coverage_lock.bzl", "coverage_env", "requirement_manifest", "run_lock_check", "test_spec_manifest")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "docs_of")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_path", "lobster_label")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "MERGE_LOBSTER_ITEMS_ATTR", "check_unique_test_labels", "lobster_level", "merge_lobster_files", "unique_test_reports")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "LOBSTER_CI_ATTR", "LOBSTER_REPORT_SUBRULES", "build_gtest_lobster", "build_lobster_report")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_attr", "report_violations")
load("//bazel/rules/rules_score/private:requirement_sources.bzl", "collect_requirement_sources", "collect_trlc_files")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:unit.bzl", "test_spec_reference")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR")
load("//bazel/rules/rules_score/private:verdict.bzl", "lobster_ci_test")

_ComponentTestsInfo = provider(
    doc = "Reports of the component tests, produced by the <name>.integration_tests helper target.",
    fields = {
        "test_results": "Depset of struct(test_label, xml).",
        "lobster_file": "gtest.lobster File of the reports, or None without executable tests.",
    },
)

# ============================================================================
# Private Rule Implementation: Component tests helper target
# ============================================================================

_ComponentUpstreamInfo = provider(
    doc = "Upstream requirement .lobster files of a component and its nested components, for their traceability reports.",
    fields = ["feature", "assumed_system"],
)

def _component_tests_impl(ctx):
    """Runs the component tests and converts their reports to one gtest.lobster.

    A separate target, because subrule_lobster_gtest names its output after the
    rule and the component already converts the unit test reports.
    """
    test_results = []
    for test_target in ctx.attr.tests:
        executable = test_target[DefaultInfo].files_to_run.executable
        if executable == None:
            message = "{}: test {} has no executable (e.g. a filegroup) and cannot be traced.".format(
                ctx.label,
                test_target.label,
            )
            report_violations(ctx.attr.maturity, [message])
            continue
        xml = subrule_gtest_report(
            "{}_{}_gtest_report".format(ctx.label.name, label_path(test_target.label).replace("/", "_")),
            executable,
            test_target[DefaultInfo].default_runfiles.files,
        )
        test_results.append(struct(test_label = test_target.label, xml = xml))

    lobster_file = None
    if test_results:
        lobster_file = build_gtest_lobster([r.xml for r in test_results])

    return [
        DefaultInfo(files = depset([lobster_file] if lobster_file else [])),
        _ComponentTestsInfo(test_results = depset(test_results), lobster_file = lobster_file),
    ]

_component_tests = rule(
    implementation = _component_tests_impl,
    doc = "Runs the component tests (googletest) and produces their gtest.lobster.",
    attrs = {
        "tests": attr.label_list(
            cfg = "exec",
            doc = "Component test targets (googletest executables).",
        ),
        "maturity": maturity_attr(
            doc = "release: a target without executable fails. development: it is skipped with a warning.",
        ),
    },
    subrules = [subrule_gtest_report, subrule_lobster_gtest],
)

# ============================================================================
# Private Rule Implementation: Component .update target
# ============================================================================

def _collect_req_lobster_files(ctx):
    """Collect CompReq .lobster files from requirements targets.

    Only ComponentRequirementsInfo targets contribute files; FeatReq and
    AssumedSystemReq targets are intentionally excluded because the coverage
    runner filters to ``kind == CompReq`` anyway.
    """
    req_lobster_files = []
    for req_target in ctx.attr.requirements:
        if ComponentRequirementsInfo in req_target:
            req_lobster_files.extend(req_target[ComponentRequirementsInfo].srcs.to_list())
    return req_lobster_files

def _component_update_impl(ctx):
    """Implementation for component.update — rewrites test_case_coverage.lock.yaml.

    Runs ``update_runner`` as an executable, passing the gtest.lobster file
    and the req lobster manifest via environment variables. The gtest.lobster
    file is *not* recomputed here: it is read off ``ComponentTestCaseCoverageInfo``
    from the sibling main component target (``ctx.attr.component``), the exact
    same File the coverage check consumes. Recomputing it independently would
    risk the two runs diverging and ``.update`` writing a lock file that the
    check then rejects.
    """

    # Collect req lobster files from requirements targets
    req_lobster_files = _collect_req_lobster_files(ctx)

    # Reuse the gtest.lobster already produced by the main component target,
    # instead of running subrule_lobster_gtest a second time.
    cov_info = ctx.attr.component[ComponentTestCaseCoverageInfo]
    gtest_lobster_file = cov_info.gtest_lobster_file
    test_specs = cov_info.test_specs.to_list()

    # Write a runfiles manifest (short paths) — used by the runner at bazel run time.
    runfiles_manifest = ctx.actions.declare_file("{}_req_lobster_runfiles_manifest.txt".format(ctx.label.name))
    ctx.actions.write(
        output = runfiles_manifest,
        content = requirement_manifest(req_lobster_files, "short_path"),
    )
    spec_manifest = ctx.actions.declare_file("{}_test_spec_runfiles_manifest.txt".format(ctx.label.name))
    ctx.actions.write(
        output = spec_manifest,
        content = test_spec_manifest(test_specs, "short_path"),
    )

    # The lock file is written back to the source tree by update_runner using
    # $BUILD_WORKSPACE_DIRECTORY.  Pass only the package-relative path; no
    # symlink into runfiles is needed (the runner does not read the lock).
    lock_file = ctx.file.test_case_coverage_lock

    # Symlink the update_runner binary as the rule's executable.
    executable = ctx.actions.declare_file("{}_update_runner_bin".format(ctx.label.name))
    ctx.actions.symlink(
        output = executable,
        target_file = ctx.executable._update_runner,
        is_executable = True,
    )

    all_inputs = req_lobster_files + [s.spec_json for s in test_specs] + [gtest_lobster_file, runfiles_manifest, spec_manifest]
    if cov_info.integration_test_lobster_file:
        all_inputs.append(cov_info.integration_test_lobster_file)
    runfiles = ctx.runfiles(files = all_inputs)
    runfiles = runfiles.merge(ctx.attr._update_runner[DefaultInfo].default_runfiles)

    return [
        DefaultInfo(
            executable = executable,
            runfiles = runfiles,
        ),
        RunEnvironmentInfo(environment = coverage_env(
            "short_path",
            runfiles_manifest,
            gtest_lobster_file,
            spec_manifest,
            ctx.label,
            cov_info.integration_test_lobster_file,
        ) | {
            # Package-relative path; update_runner prepends $BUILD_WORKSPACE_DIRECTORY.
            # NOTE: ctx.label.package is "" for targets defined at the repo
            # root — do not unconditionally prepend "/", or the path becomes
            # "/test_case_coverage.lock.yaml" which Python's pathlib treats as an
            # absolute filesystem-root path when joined with the workspace
            # dir (silently discarding the workspace dir and failing with a
            # permission error instead of writing into the source tree).
            # Named distinctly from TEST_CASE_COVERAGE_LOCK_FILE (used by the
            # check action below) because the two runners require different
            # kinds of paths: this one is workspace-relative, that one is a
            # directly resolvable/exec path.
            "TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH": (ctx.label.package + "/" + lock_file.basename) if ctx.label.package else lock_file.basename,
        }),
    ]

_component_update = rule(
    implementation = _component_update_impl,
    doc = "Refreshes component test_case_coverage.lock.yaml with current test coverage.",
    attrs = {
        "requirements": attr.label_list(
            default = [],
            providers = [[ComponentRequirementsInfo], [FeatureRequirementsInfo], [AssumedSystemRequirementsInfo]],
            doc = "Requirements targets forwarded from the component() macro. Only ComponentRequirementsInfo targets contribute files; FeatReq and AssumedSystemReq labels are accepted so the macro can pass its full requirements list through without filtering.",
        ),
        "component": attr.label(
            mandatory = True,
            providers = [ComponentTestCaseCoverageInfo],
            doc = "The sibling main component() target (self). Supplies the shared gtest.lobster File via ComponentTestCaseCoverageInfo so .update reuses the exact same artifact as the coverage check, instead of recomputing it.",
        ),
        "test_case_coverage_lock": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "Committed test_case_coverage.lock.yaml file to overwrite.",
        ),
        "_update_runner": attr.label(
            doc = "test_case_coverage update runner executable.",
            default = Label("//bazel/rules/rules_score/src/test_case_coverage:update_runner"),
            executable = True,
            cfg = "exec",
        ),
    },
    executable = True,
)

# ============================================================================
# Private Rule Implementation: Component main rule
# ============================================================================

def _component_impl(ctx):
    """Implementation for component rule.

    Collects component requirements, units, and tests and provides them
    through the ComponentInfo provider.

    Args:
        ctx: Rule context

    Returns:
        List of providers including DefaultInfo and ComponentInfo
    """

    # -------------------------------------------------------------------------
    # Sphinx Docs: the component page, above the subtrees of its component
    # requirements, nested components and units.
    #
    # Only ComponentRequirementsInfo-providing targets contribute their
    # rendered RST here. feature_requirements / assumed_system_requirements
    # targets are commonly also listed in `requirements` (see below) purely so
    # their .lobster file can resolve derived_from references from the component
    # requirements; they are already rendered once at the dependable_element
    # level, so re-rendering them per component would duplicate the upstream
    # requirements page across every component that references the same item.
    # -------------------------------------------------------------------------
    docs = component_docs(
        ctx,
        requirements = [
            docs_of("component_requirements", target)
            for target in ctx.attr.requirements
            if ComponentRequirementsInfo in target and SphinxSourcesInfo in target
        ],
        components = [
            docs_of("component", target)
            for target in ctx.attr.components
            if ComponentInfo in target and UnitInfo not in target and SphinxSourcesInfo in target
        ],
        units = [
            docs_of("unit", target)
            for target in ctx.attr.components
            if UnitInfo in target and SphinxSourcesInfo in target
        ],
        documentation = ctx.files.documentation,
    )

    # -------------------------------------------------------------------------
    # Lobster Tracing: collect .lobster files from component_requirements targets
    # and from upstream requirements targets -- feature_requirements, or
    # assumed_system_requirements when a SEooC traces component requirements
    # directly to ASRs without a feature requirements layer. Each feeds its own
    # level of the config, so derived_from references resolve either way.
    # -------------------------------------------------------------------------
    req_sources = collect_requirement_sources(ctx.attr.requirements)
    req_lobster_files = req_sources.component
    req_lobster_transitive_files = list(req_sources.component)
    req_trlc_files = collect_trlc_files(ctx.attr.requirements)
    feat_req_lobster_files = req_sources.feature
    asr_lobster_files = req_sources.assumed_system

    # Requirements of nested components derive from their upstream requirements.
    for component in ctx.attr.components:
        if _ComponentUpstreamInfo in component:
            feat_req_lobster_files.append(component[_ComponentUpstreamInfo].feature)
            asr_lobster_files.append(component[_ComponentUpstreamInfo].assumed_system)

    # Bubble up requirement lobster files from nested components so
    # dependable_element sees the full tree, not just this component's own
    # requirements (ComponentInfo.requirements itself is intentionally scoped
    # to only this component's own explicitly-listed requirements).
    for component in ctx.attr.components:
        if ComponentInfo in component:
            if component[ComponentInfo].requirements_transitive:
                req_lobster_transitive_files.append(component[ComponentInfo].requirements_transitive)
            req_trlc_files.append(component[ComponentInfo].requirements_trlc)

    req_lobster_depset = depset(transitive = req_lobster_files)
    req_lobster_transitive_depset = depset(transitive = req_lobster_transitive_files)
    feat_req_lobster_depset = depset(transitive = feat_req_lobster_files)
    asr_lobster_depset = depset(transitive = asr_lobster_files)

    # Collect nested components
    components_depset = depset(ctx.attr.components)

    # -------------------------------------------------------------------------
    # Collect Dependencies and Certification Scopes from sub-components/units
    # -------------------------------------------------------------------------
    collected_certified_scopes = []
    collected_dependencies = []
    for component in ctx.attr.components:
        if UnitInfo in component:
            if component[UnitInfo].dependent_labels:
                collected_dependencies.append(component[UnitInfo].dependent_labels)
        if ComponentInfo in component:
            if component[ComponentInfo].dependent_labels:
                collected_dependencies.append(component[ComponentInfo].dependent_labels)
        if CertifiedScope in component:
            collected_certified_scopes.append(component[CertifiedScope].transitive_scopes)

    # -------------------------------------------------------------------------
    # Propagate Tracing Files: collect .lobster files from sub-components
    # and unit test results from units (to be converted to gtest.lobster below)
    # -------------------------------------------------------------------------
    collected_unit_test_results = []
    collected_nested_test_results = []
    collected_test_specs = [depset([
        struct(reference = reference, spec_json = spec[TestSpecificationInfo].spec_json)
        for spec, reference in ctx.attr.test_specs.items()
    ])]
    collected_tests = []
    collected_integration_tests = []
    collected_integration_test_results = []
    collected_architecture = []
    collected_coverage = []
    for component in ctx.attr.components:
        if UnitInfo in component:
            collected_unit_test_results.append(getattr(component[UnitInfo], "test_results", depset()))
            collected_test_specs.append(component[UnitInfo].test_specs)
        if ComponentTestCaseCoverageInfo in component:
            collected_test_specs.append(component[ComponentTestCaseCoverageInfo].test_specs)
            collected_coverage.append(component[ComponentTestCaseCoverageInfo].coverage_lobster_files)
        if ComponentInfo in component:
            if component[ComponentInfo].tests:
                collected_tests.append(component[ComponentInfo].tests)
            nested_test_results = getattr(component[ComponentInfo], "test_results", None)
            if nested_test_results:
                collected_nested_test_results.append(nested_test_results)
            collected_integration_tests.append(component[ComponentInfo].integration_tests)
            collected_integration_test_results.append(component[ComponentInfo].integration_test_results)
            if component[ComponentInfo].architecture:
                collected_architecture.append(component[ComponentInfo].architecture)

    # Convert unit test XML files to a single gtest.lobster file
    gtest_lobster_file = build_gtest_lobster(unique_test_reports(collected_unit_test_results))

    integration_test_lobster_file = None
    own_integration_test_results = depset()
    if ctx.attr.component_tests:
        tests_info = ctx.attr.component_tests[_ComponentTestsInfo]
        integration_test_lobster_file = tests_info.lobster_file
        own_integration_test_results = tests_info.test_results
    check_unique_test_labels(
        ctx.label,
        depset(transitive = collected_unit_test_results + collected_nested_test_results),
        depset(transitive = [own_integration_test_results] + collected_integration_test_results),
    )

    # -------------------------------------------------------------------------
    # Architecture Lobster: generate architecture.lobster for this component
    # Creates a single lobster item representing the component, referencing
    # all component requirements allocated to it through Bazel.
    # -------------------------------------------------------------------------
    arch_lobster_file = None
    if req_lobster_files:
        arch_lobster_file = ctx.actions.declare_file(ctx.attr.name + "_architecture.lobster")
        arch_to_reqs_args = ctx.actions.args()
        arch_to_reqs_args.add("--component-name", lobster_label(ctx.label))
        arch_to_reqs_args.add("--build-file", ctx.label.package + "/BUILD")
        arch_to_reqs_args.add("--output", arch_lobster_file)
        arch_to_reqs_args.add("--req-lobster")
        arch_to_reqs_args.add_all(req_lobster_depset)

        ctx.actions.run(
            inputs = req_lobster_depset.to_list(),
            outputs = [arch_lobster_file],
            executable = ctx.executable._arch_to_reqs_from_lobster,
            arguments = [arch_to_reqs_args],
            progress_message = "Generating architecture lobster for %s" % ctx.label,
        )

    # -------------------------------------------------------------------------
    # Lobster tracing policy: the levels are fixed, only their sources vary.
    # -------------------------------------------------------------------------
    # The report covers this component and everything nested in it.
    requirement_files = req_lobster_transitive_depset.to_list()
    architecture_files = depset(
        [arch_lobster_file] if arch_lobster_file else [],
        transitive = collected_architecture,
    )
    unit_test_files = depset([gtest_lobster_file], transitive = collected_tests)
    integration_test_files = depset(
        [integration_test_lobster_file] if integration_test_lobster_file else [],
        transitive = collected_integration_tests,
    )

    # A unit shared by nested components brings its tests along each path.
    merged_unit_test_files, _ = merge_lobster_files(
        ctx,
        unit_test_files.to_list(),
        ctx.attr.name + "_unit_tests.lobster",
        kind = "activity",
    )

    # Every requirement needs a test and every test a requirement. Without
    # requirements there is nothing to trace to.
    test_trace_to = ["Component Requirements"] if requirement_files else []
    requirement_requires = [["Unit Test", "Integration Test"], ["Architecture"]] if requirement_files else []

    lobster = build_lobster_report(
        ctx,
        config_name = ctx.attr.name + "_traceability_config.yaml",
        levels = [
            lobster_level("requirements", "Assumed System Requirements", asr_lobster_depset.to_list(), emit_empty = True),
            lobster_level("requirements", "Feature Requirements", feat_req_lobster_depset.to_list(), emit_empty = True),
            lobster_level("requirements", "Component Requirements", requirement_files, emit_empty = True, requires = requirement_requires),
            lobster_level("implementation", "Architecture", architecture_files.to_list(), trace_to = ["Component Requirements"], emit_empty = True),
            lobster_level("activity", "Unit Test", merged_unit_test_files, trace_to = test_trace_to, emit_empty = True),
            lobster_level("activity", "Integration Test", integration_test_files.to_list(), trace_to = test_trace_to, emit_empty = True),
        ],
    )

    test_specs_depset = depset(transitive = collected_test_specs)
    own_coverage = []
    lock_findings = None
    if ctx.file.test_case_coverage_lock:
        lock_check = run_lock_check(
            ctx,
            ctx.file.test_case_coverage_lock,
            req_lobster_depset.to_list(),
            gtest_lobster_file,
            integration_test_lobster_file,
            test_specs_depset.to_list(),
        )
        own_coverage.append(lock_check.lobster)
        lock_findings = lock_check.findings

    ci_test = lobster_ci_test(
        ctx,
        lobster.report,
        ctx.attr.maturity,
        "{}_lobster_ci_test_executable".format(ctx.attr.name),
        findings = lock_findings,
    )

    return [
        # DefaultInfo: lobster report as build output + CI test executable
        DefaultInfo(
            runfiles = ci_test.runfiles,
            files = depset([lobster.report, lobster.html_report]),
            executable = ci_test.executable,
        ),
        # CertifiedScope: propagate certification scopes upward
        CertifiedScope(transitive_scopes = depset(transitive = collected_certified_scopes)),
        # ComponentInfo: lobster traceability files for requirements, architecture and tests; propagated up to dependable_element
        # (tests: own unit gtest.lobster, informational; dependable_element converts test_results itself)
        ComponentInfo(
            name = ctx.label.name,
            design_name = ctx.attr.design_name or ctx.label.name,
            requirements = req_lobster_depset,
            requirements_transitive = req_lobster_transitive_depset,
            requirements_trlc = depset(transitive = req_trlc_files),
            components = components_depset,
            tests = unit_test_files,
            test_results = depset(transitive = collected_unit_test_results + collected_nested_test_results),
            integration_tests = integration_test_files,
            integration_test_results = depset(transitive = [own_integration_test_results] + collected_integration_test_results),
            architecture = architecture_files,
            dependent_labels = depset(transitive = collected_dependencies),
            maturity = ctx.attr.maturity,
        ),
        ComponentTestCaseCoverageInfo(
            coverage_lobster_files = depset(own_coverage, transitive = collected_coverage),
            gtest_lobster_file = gtest_lobster_file,
            integration_test_lobster_file = integration_test_lobster_file,
            test_case_coverage_lock_file = ctx.file.test_case_coverage_lock,
            test_specs = test_specs_depset,
        ),
        _ComponentUpstreamInfo(
            feature = feat_req_lobster_depset,
            assumed_system = asr_lobster_depset,
        ),
        # SphinxSourcesInfo: the component page and everything below it
        docs.info,
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_component_test = rule(
    implementation = _component_impl,
    doc = "Defines a software component composed of multiple units for S-CORE process compliance",
    attrs = dict(LOBSTER_CI_ATTR | MERGE_LOBSTER_ITEMS_ATTR | VERBOSITY_ATTR, **{
        "design_name": attr.string(
            default = "",
            doc = "Name matched against the PlantUML component-diagram alias; defaults to name.",
        ),
        "requirements": attr.label_list(
            default = [],
            providers = [[ComponentRequirementsInfo], [FeatureRequirementsInfo], [AssumedSystemRequirementsInfo]],
            doc = "Component requirements artifacts (component_requirements, feature_requirements or " +
                  "assumed_system_requirements targets)",
        ),
        "components": attr.label_list(
            providers = [[ComponentInfo], [UnitInfo]],
            doc = "Nested component or unit targets (components can contain both components and units)",
        ),
        "component_tests": attr.label(
            providers = [_ComponentTestsInfo],
            doc = "Helper target running the component tests; set by the component() macro.",
        ),
        "test_case_coverage_lock": attr.label(
            allow_single_file = True,
            doc = "Optional committed test_case_coverage.lock.yaml file for coverage validation",
        ),
        "test_specs": attr.label_keyed_string_dict(
            default = {},
            providers = [TestSpecificationInfo],
            doc = "test_specification targets of the component tests, each mapped to the label as written in the component macro's test_specs.",
        ),
        "documentation": attr.label_list(
            allow_files = [".md", ".rst"],
            default = [],
            doc = "Sphinx pages staged under Test Specifications. They are not component requirements and do not enter the component trace report.",
        ),
        "maturity": maturity_attr(
            doc = "release: traceability findings and test case coverage lock drift fail the test. development: they are reported as warnings.",
        ),
        "_test_runner": attr.label(
            default = Label("//bazel/rules/rules_score/src/test_case_coverage:test_runner"),
            executable = True,
            cfg = "exec",
            doc = "Compares test_case_coverage.lock.yaml with the computed coverage and writes the findings the test reports.",
        ),
        "_arch_to_reqs_from_lobster": attr.label(
            default = Label("//bazel/rules/rules_score:arch_to_reqs_from_lobster"),
            executable = True,
            cfg = "exec",
            doc = "Tool to extract component requirements and generate architecture .lobster items for component traceability",
        ),
    }),
    subrules = LOBSTER_REPORT_SUBRULES,
    test = True,
)

# ============================================================================
# Public Macro
# ============================================================================

def component(
        name,
        tests = [],
        requirements = None,
        components = [],
        test_case_coverage_lock = None,
        test_specs = [],
        design_name = None,
        documentation = [],
        maturity = "release",
        testonly = True,
        **kwargs):
    """Define a software component following S-CORE process guidelines.

    A component is a collection of related units that together provide
    a specific functionality. It consists of:

    - Component requirements: Requirements specification for the component
    - Components: Nested components (for hierarchical structures)
    - Tests: Component tests that verify the component as a whole
    - Coverage: Optional test case coverage traceability (if test_case_coverage_lock provided)

    The full Bazel label identifies the component in documentation;
    `design_name` matches it to the static diagram.

    Example:

    ```starlark
    component(name = "MyComponent", components = [":MyUnit"])
    ```

    Args:
        name: {type}`str` The name of the component. Used as the target name.
        requirements: {type}`list[label] | None` List of labels to component_requirements targets
            that define the requirements for this component. A
            feature_requirements or assumed_system_requirements target may
            also be listed here so its .lobster file is available to resolve
            derived_from references from the component requirements; only
            component_requirements targets contribute rendered RST to the
            component's Sphinx docs, so listing an upstream requirements
            target does not duplicate it in the generated documentation.
            A SEooC that derives its component requirements directly from
            Assumed System Requirements (without an intermediate feature
            requirements layer) lists the assumed_system_requirements target
            here.
        components: {type}`list[label]` List of unit or nested component targets.
        tests: {type}`list[label]` List of googletest targets that verify the component as a
            whole. They run as build actions of the `<name>.integration_tests`
            helper target and are traced as the "Integration Test" level.
            A target without an executable (e.g. a filegroup) fails the
            analysis; at `maturity = "development"` it is skipped with a
            warning. A test must not also be a unit test or a test of another
            component.
        test_specs: {type}`list[label]` Optional list of labels to test_specification targets that
            the component tests reference with `RecordProperty("test-spec", "<label>")`,
            spelled as written here (a package-relative `":name"` is spelled
            `"//<package>:name"`). Specs of units are available as well.
        test_case_coverage_lock: {type}`label | None` Optional label to committed test_case_coverage.lock.yaml file.
            If provided, a build action of the component compares the computed test coverage
            against the committed lock and `bazel test` of the component reports drift as an
            error, or as a warning at `maturity = "development"`. Enables the `.update` target
            for refreshing the lock.
        design_name: {type}`str | None` Optional name matched against the PlantUML component-diagram
            alias, decoupled from the Bazel target name (analogous to py_binary's
            `main`). Defaults to name.
        documentation: {type}`list[label]` Optional Sphinx pages staged under Test
            Specifications. They are not component requirements and do not enter
            the component trace report.
        maturity: {type}`str` "release" (default): traceability findings and coverage lock
            drift fail `bazel test`. "development": both are reported as warnings.
        testonly: {type}`bool` If true, only testonly targets can depend on this component.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))

    component_tests = None
    if tests:
        component_tests = ":" + name + ".integration_tests"
        _component_tests(
            name = name + ".integration_tests",
            tests = tests,
            maturity = maturity,
            testonly = testonly,
            tags = kwargs.get("tags"),
            target_compatible_with = kwargs.get("target_compatible_with"),
            visibility = ["//visibility:private"],
        )

    _component_test(
        name = name,
        requirements = requirements,
        components = components,
        component_tests = component_tests,
        test_case_coverage_lock = test_case_coverage_lock,
        test_specs = {spec: test_spec_reference(spec) for spec in test_specs},
        design_name = design_name or "",
        documentation = documentation,
        maturity = maturity,
        testonly = testonly,
        **kwargs
    )

    # Create .update target if test_case_coverage_lock is provided
    if test_case_coverage_lock:
        _component_update(
            name = name + ".update",
            requirements = requirements or [],
            component = ":" + name,
            test_case_coverage_lock = test_case_coverage_lock,
            testonly = testonly,
            tags = kwargs["tags"],
            visibility = kwargs.get("visibility"),
        )
