# *******************************************************************************
# Copyright (c) 2026 Contributors to the Eclipse Foundation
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
"""Evidence of a dependable element: structural findings, coverage checks and traceability inputs."""

load("@lobster//:lobster.bzl", "LobsterProvider")
load(
    "//bazel/rules/rules_score:providers.bzl",
    "ArchitecturalDesignInfo",
    "CertifiedScope",
    "ComponentInfo",
    "ComponentTestCaseCoverageInfo",
    "DependabilityAnalysisInfo",
    "DependableElementInfo",
    "UnitInfo",
)
load("//bazel/rules/rules_score/private:collect.bzl", "merge_file_lists_by_name")
load("//bazel/rules/rules_score/private:de_checks.bzl", "structural_findings")
load(
    "//bazel/rules/rules_score/private:lobster_config.bzl",
    "check_unique_test_labels",
    "merge_lobster_files",
    "unique_test_reports",
)
load("//bazel/rules/rules_score/private:lobster_report.bzl", "build_gtest_lobster")
load("//bazel/rules/rules_score/private:requirement_sources.bzl", "collect_requirement_sources", "collect_trlc_files")

def collect_certification(ctx):
    """Collects the certified scopes and unit dependency closures of the element.

    Args:
        ctx: Rule context of the dependable element index.

    Returns:
        struct(scopes, dependent_labels): lists of depsets; the scopes include those of the
        dependable element dependencies.
    """
    scopes = []
    dependent_labels = []
    for comp_target in ctx.attr.components:
        if ComponentInfo in comp_target and comp_target[ComponentInfo].dependent_labels:
            dependent_labels.append(comp_target[ComponentInfo].dependent_labels)
        if CertifiedScope in comp_target:
            scopes.append(comp_target[CertifiedScope].transitive_scopes)
    for dep in ctx.attr.deps:
        if CertifiedScope in dep:
            scopes.append(dep[CertifiedScope].transitive_scopes)
    return struct(scopes = scopes, dependent_labels = dependent_labels)

def write_structural_findings(ctx, hierarchy, certification):
    """Writes the certified scope, integrity level and maturity findings, one per line.

    The verdict test reports them; the file is empty when there are none.

    Args:
        ctx: Rule context of the dependable element index.
        hierarchy: Result of `walk_hierarchy`.
        certification: Result of `collect_certification`.

    Returns:
        File containing the findings.
    """
    maturity_subjects = [
        struct(kind = "unit", label = unit.label, maturity = unit[UnitInfo].maturity)
        for unit in hierarchy.units.values()
    ]
    maturity_subjects.extend([
        struct(kind = "component", label = component.label, maturity = component[ComponentInfo].maturity)
        for component in hierarchy.components
    ])
    development_designs = {
        design: True
        for unit in hierarchy.units.values()
        for design in unit[UnitInfo].development_designs
    }
    maturity_subjects.extend([
        struct(kind = "unit design", label = design, maturity = "development")
        for design in development_designs
    ])
    maturity_subjects.extend([
        struct(kind = "safety analysis", label = analysis.label, maturity = analysis.maturity)
        for da_target in ctx.attr.dependability_analysis
        if DependabilityAnalysisInfo in da_target
        for analysis in da_target[DependabilityAnalysisInfo].safety_analyses
    ])
    maturity_subjects.extend([
        struct(kind = "architectural design", label = ad.label, maturity = ad[ArchitecturalDesignInfo].maturity)
        for ad in ctx.attr.architectural_design
        if ArchitecturalDesignInfo in ad
    ])
    dependable_element_deps = [dep[DependableElementInfo] for dep in ctx.attr.deps if DependableElementInfo in dep]
    maturity_subjects.extend([
        struct(kind = "dependable element", label = dep.label, maturity = dep.maturity)
        for dep in dependable_element_deps
    ])
    findings = structural_findings(
        label = ctx.label.same_package_label(ctx.attr.module_name),
        maturity = ctx.attr.maturity,
        integrity_level = ctx.attr.integrity_level,
        certified_scopes = depset(transitive = certification.scopes).to_list(),
        unit_dependency_closures = depset(transitive = certification.dependent_labels).to_list(),
        integrity_dependencies = dependable_element_deps,
        maturity_subjects = maturity_subjects,
    )
    findings_file = ctx.actions.declare_file(ctx.label.name + "/structural_findings.txt")
    ctx.actions.write(
        output = findings_file,
        content = "".join([finding + "\n" for finding in findings]),
    )
    return findings_file

def collect_all_trlc_files(ctx):
    """Returns the TRLC files of all requirement levels, checked together by the TRLC plugin checks.

    Args:
        ctx: Rule context of the dependable element index.

    Returns:
        depset of TRLC files.
    """
    trlc_files = collect_trlc_files(ctx.attr.requirements)
    for comp_target in ctx.attr.components:
        if ComponentInfo in comp_target:
            trlc_files.append(comp_target[ComponentInfo].requirements_trlc)
    return depset(transitive = trlc_files)

def _component_sources(ctx):
    """Collects the lobster inputs the components contribute."""
    requirements = []
    test_results = []
    integration_tests = []
    integration_test_results = []
    architecture = []
    for comp_target in ctx.attr.components:
        if ComponentInfo in comp_target:
            comp_info = comp_target[ComponentInfo]
            if comp_info.requirements_transitive:
                requirements.append(comp_info.requirements_transitive)
            test_results.append(getattr(comp_info, "test_results", depset()))
            integration_tests.append(comp_info.integration_tests)
            integration_test_results.append(comp_info.integration_test_results)
            if comp_info.architecture:
                architecture.append(comp_info.architecture)

    # A test target may be attached to units of different components (siblings
    # or parent and child), each reporting it. It is converted once here so
    # lobster sees every test item a single time.
    unit_tests = []
    if test_results:
        unit_tests = [build_gtest_lobster(unique_test_reports(test_results))]
    check_unique_test_labels(
        ctx.label,
        depset(transitive = test_results),
        depset(transitive = integration_test_results),
    )
    return struct(
        requirements = depset(transitive = requirements).to_list(),
        architecture = depset(transitive = architecture).to_list(),
        unit_tests = unit_tests,
        integration_tests = depset(transitive = integration_tests).to_list(),
    )

def _safety_analysis_lobster(ctx):
    """Merges the safety analysis lobster files by name; an item shared by analyses is kept once.

    Returns:
        (dict of canonical name to lobster files, merge action outputs)
    """
    by_name = {}
    for da_target in ctx.attr.dependability_analysis:
        if DependabilityAnalysisInfo in da_target:
            merge_file_lists_by_name(by_name, da_target[DependabilityAnalysisInfo].lobster_files)

    files = []
    for name in list(by_name.keys()):
        by_name[name], merged_files = merge_lobster_files(
            ctx,
            by_name[name],
            "{}/merged_{}".format(ctx.label.name, name),
        )
        files.extend(merged_files)
    return (by_name, files)

def _manual_analysis_files(ctx):
    files_by_input_path = {}
    for target in ctx.attr.manual_analysis:
        files_by_path = {file.path: file for file in target[DefaultInfo].files.to_list()}
        for path in target[LobsterProvider].lobster_input.values():
            if path not in files_by_path:
                fail("manual_analysis target {} must export LOBSTER input '{}' in DefaultInfo.files".format(target.label, path))
            files_by_input_path[path] = files_by_path[path]
    return files_by_input_path.values()

def _lobster_files(targets):
    """Returns the ``.lobster`` files of ``targets``."""
    return [
        lobster_file
        for target in targets
        for lobster_file in target.files.to_list()
        if lobster_file.extension == "lobster"
    ]

def collect_coverage_files(ctx):
    """Returns the coverage `.lobster` files of the lock checks run by the components."""
    return depset(transitive = [
        component[ComponentTestCaseCoverageInfo].coverage_lobster_files
        for component in ctx.attr.components
        if ComponentTestCaseCoverageInfo in component
    ]).to_list()

def collect_traceability_sources(ctx, aous, coverage_files):
    """Collects the inputs of the traceability report.

    Args:
        ctx: Rule context of the dependable element index.
        aous: Result of `collect_aous`.
        coverage_files: Result of `collect_coverage_files`.

    Returns:
        struct(sources, files): the sources for `build_de_traceability_report` and the files
        produced while collecting them.
    """
    requirement_sources = collect_requirement_sources(ctx.attr.requirements)
    components = _component_sources(ctx)
    safety_analysis, files = _safety_analysis_lobster(ctx)

    public_api = []
    for ad_target in ctx.attr.architectural_design:
        if ArchitecturalDesignInfo in ad_target:
            public_api.extend(ad_target[ArchitecturalDesignInfo].public_api_lobster_files.to_list())

    sources = struct(
        asr = depset(transitive = requirement_sources.assumed_system).to_list(),
        feature_requirements = depset(transitive = requirement_sources.feature).to_list(),
        received_aous = aous.received_list,
        component_requirements = components.requirements,
        unit_tests = components.unit_tests,
        integration_tests = components.integration_tests,
        coverage = coverage_files,
        architecture = components.architecture,
        public_api = public_api,
        failure_modes = safety_analysis.get("failuremodes.lobster", []),
        root_causes = safety_analysis.get("fta_root_causes.lobster", []),
        assessments = safety_analysis.get("assessments.lobster", []),
        own_aous = aous.own_list,
        forwarded_aou_markers = aous.markers,
        manual_analysis = _manual_analysis_files(ctx),
        # Optional, empty for every existing element. A test specification traces
        # to feature requirements; a test case traces to a test specification.
        test_specifications = _lobster_files(ctx.attr.test_specification_traces),
        test_cases = _lobster_files(ctx.attr.test_case_traces),
        test_sources = ctx.files.test_sources,
    )
    return struct(sources = sources, files = files)
