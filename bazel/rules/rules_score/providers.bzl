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
Shared providers for S-CORE documentation build rules.

This module defines providers that are shared across multiple documentation
build rules to enable consistent Sphinx documentation generation.
"""

# ============================================================================
# Provider Definitions
# ============================================================================

# Preserve public provider name for existing consumers.
# buildifier: disable=name-conventions
CertifiedScope = provider(
    doc = """Holds the scope labels that are certified by this target.

    This provider aggregates the list of labels which are under the
    certification scope of this target.

    Valid values are either:
    * an existing label
    * a package (e.g. //some/package:__pkg__)
    * a package and its subpackages (e.g. //some/package:__subpackages__)

    This follows the Bazel visibility patterns.
    Note that broad visibility labels (//visibility:public or //visibility:private)
    do not make sense for this kind of scoping and are thus not functional.
    """,
    fields = {
        "transitive_scopes": "Depset of Labels (packages or targets) that are under the certification scope of this target, collected transitively.",
    },
)

SphinxSourcesInfo = provider(
    doc = """Documentation subtree of a work product.

    Rules that produce documentation return this to take part in the documentation of
    a `dependable_element`.

    A fileset is `struct(files, prefix, strip_prefix)`: each File of the tuple `files`
    belongs at `prefix + file.short_path.removeprefix(strip_prefix)` of the doc tree.

    A provider without `entries` and `files` is still accepted, with a deprecation
    warning, until 4.0.0.
    """,
    fields = {
        "entries": "List of doc paths (path in the doc tree without suffix) of the pages a parent lists in its toctree.",
        "files": "Depset of filesets of the whole subtree.",
        "srcs": "Deprecated, removed in 4.0.0: depset of the files of this rule, except pages without a toctree entry.",
        "deps": "Deprecated, removed in 4.0.0: depset of the files of this rule and of the rules below it.",
        "aux_srcs": "Deprecated, removed in 4.0.0: depset of the pages of this rule and of the rules below it without a toctree entry.",
    },
)

UnitInfo = provider(
    doc = "Provider for unit artifacts.",
    fields = {
        "name": "Name of the unit target.",
        "design_name": "Name used to match this unit against its PlantUML component-diagram alias; defaults to name.",
        "unit_design": "Depset of design artifact files (PlantUML diagrams, RST documents, etc.).",
        "unit_design_static_fbs": "Depset of FlatBuffers binaries generated from static unit_design diagrams.",
        "unit_design_dynamic_fbs": "Depset of FlatBuffers binaries generated from dynamic unit_design diagrams.",
        "implementation_class_fbs": "Depset of FlatBuffers binaries generated from implementation class diagrams.",
        "implementation_sequence_fbs": "Depset of FlatBuffers binaries generated from implementation sequence diagrams.",
        "implementation": "Depset of implementation targets (cc_library, rust_library, etc.).",
        "tests": "Depset of test targets (cc_test, rust_test, etc.).",
        "test_results": "Depset of struct(test_label, xml): the gtest XML report of each attached test target with the label of that target. Lets a component report a test target shared by several units only once.",
        "test_specs": "Depset of struct(reference, spec_json): each test_specification of the unit, with the label as written in the unit's test_specs (how test cases reference it) and its normalized JSON File.",
        "dependent_labels": "Depset containing one struct for this unit with its label and a depset of transitive implementation dependency labels.",
        "maturity": "Unit verdict maturity: `release` fails the unit test on findings; `development` reports findings as warnings.",
        "development_designs": "List of the labels of the `unit_design` targets of `maturity = \"development\"`; a release dependable_element rejects them.",
        "validation_log": "Deprecated, always None: unit validation runs as a test. Will be removed in 4.0.0.",
    },
)

FeatureRequirementsInfo = provider(
    doc = "Provider for feature requirements artifacts.",
    fields = {
        "srcs": "Depset of .lobster traceability files generated from TRLC requirement sources.",
        "assumed_system_srcs": "Depset of .lobster files of the assumed_system_requirements targets in `deps`, so `derived_from` references resolve.",
        "name": "Name of the requirements target.",
    },
)

ComponentRequirementsInfo = provider(
    doc = "Provider for component requirements artifacts.",
    fields = {
        "srcs": "Depset of .lobster traceability files generated from TRLC requirement sources. Includes `derived_from` as a tracing target, including any AoU references within it.",
        "name": "Name of the requirements target.",
    },
)

AssumedSystemRequirementsInfo = provider(
    doc = "Provider for assumed system requirements artifacts.",
    fields = {
        "srcs": "Depset of .lobster traceability files generated from TRLC requirement sources.",
        "name": "Name of the requirements target.",
    },
)

AnalysisInfo = provider(
    doc = "Provider for safety analysis traceability artifacts (lobster files).",
    fields = {
        "name": "Name of the analysis target.",
        "lobster_files": "Dict mapping canonical lobster file names to File objects " +
                         "(e.g. {'failuremodes.lobster': File, 'assessments.lobster': File}).",
    },
)

SafetyAnalysisInfo = provider(
    doc = "Provider on safety_analysis targets: the typed inputs of the dependability_analysis and dependable_element.",
    fields = {
        "name": "Name of the safety_analysis target.",
        "failure_mode_lobster": "Depset with the merged failure-mode .lobster file (empty without failure modes).",
        "root_cause_lobster": "Depset with the root-cause .lobster file (empty without fault-tree diagrams).",
        "assessment_lobster": "Depset with the root-cause-assessment .lobster file (empty without assessments).",
        "aou_targets": "List of the assumptions_of_use Targets passed as `safety_measures`.",
        "rst": "File: the rendered safety_analysis.rst page.",
        "maturity": "String – 'release' or 'development'. A release dependable_element rejects 'development' safety analyses.",
    },
)

SafetyAnalysisProviderInfo = provider(
    doc = "Provider on safety_analysis targets: the AoU targets the analysis consumes as safety measures.",
    fields = {
        "aou_targets": "List of the assumptions_of_use Targets passed as `safety_measures`; a dependable_element derives its own AoUs from them.",
    },
)

FailureModesInfo = provider(
    doc = "Provider on failure_modes targets: the FailureMode records and their traceability file.",
    fields = {
        "srcs": "Depset of .lobster traceability files generated from the FailureMode TRLC sources.",
        "name": "Name of the failure_modes target.",
        "public_api_lobster_files": "Depset of .lobster files of the public APIs in `deps`.",
    },
)

FaultTreesInfo = provider(
    doc = "Provider on fault_trees targets: the root causes generated from the fault-tree diagrams.",
    fields = {
        "fta_package": "TRLC package name of the generated fta_events.trlc.",
        "fta_events": "File: generated fta_events.trlc (RootCause records).",
        "fault_trees": "File: generated fault_trees.json, the failure modes, root causes and transfers each diagram draws.",
        "diagrams": "List of authored fault-tree .puml Files.",
        "lobster_files": "Dict mapping the canonical lobster file name ('fta_root_causes.lobster') to its File.",
    },
)

AssumptionsOfUseInfo = provider(
    doc = "Provider for assumptions of use artifacts.",
    fields = {
        "aou_lobster": "Depset of .lobster traceability files generated from the AoU TRLC sources themselves (used for forwarding to dependees).",
        "name": "Name of the assumptions of use (or dependable_element) target.",
    },
)

ForwardedAoUInfo = provider(
    doc = """Carries AoU lobster files that dependees must satisfy.

    When a dependable element is listed in another element's `deps`, the
    dependee receives this element's AoUs and must either link them in its
    lobster traceability report or further-forward them.
    """,
    fields = {
        "own_aou_lobster": "Depset of .lobster files from this element's own assumptions_of_use (always forwarded to dependees).",
        "chain_forwarded_lobster": "Depset of .lobster files for received AoUs being further-forwarded (selected via aou_forwarding YAML).",
    },
)

ComponentInfo = provider(
    doc = "Provider for component artifacts.",
    fields = {
        "name": "Name of the component target.",
        "design_name": "Name used to match this component against its PlantUML component-diagram alias; defaults to name.",
        "requirements": "Depset of component requirement traceability files (.lobster) collected from this component's own ComponentRequirementsInfo targets only (CompReq kind); not rolled up from nested components. Does not include feature or assumed-system requirement files. Consumed only by dependable_element's test-case-coverage-lock check. Includes `derived_from` tracing targets, including any AoU references within it (resolved only at the dependable_element level).",
        "requirements_transitive": "Depset of component requirement traceability files (.lobster), rolled up transitively from this component and all nested components. Consumed by dependable_element to build the aggregated 'Component Requirements' traceability report tier.",
        "requirements_trlc": "Depset of TRLC files (specification and requirement sources, including upstream requirements) of the requirements targets of this component and all nested components. Consumed by dependable_element for the ASIL coverage check.",
        "components": "Depset of nested component and/or unit Targets that comprise this component.",
        "tests": "Depset of test traceability files (.lobster) generated from unit test results, collected transitively from all nested components and units.",
        "test_results": "Depset of struct(test_label, xml) of the unit test reports of this component's units and all nested components. Lets dependable_element report a test target shared by units of different components only once.",
        "integration_tests": "Depset of test traceability files (.lobster) of the component tests (`tests` attribute), collected transitively from this component and all nested components.",
        "integration_test_results": "Depset of struct(test_label, xml) of the component test reports of this component and all nested components.",
        "architecture": "Depset of architecture traceability files (.lobster) generated from unit architectural designs, collected transitively from all nested components and units.",
        "dependent_labels": "Depset of per-unit structs containing each unit label and its transitive implementation dependency depset, collected from nested units and components for certification scope validation.",
        "maturity": "String – 'release' or 'development'; the component verdict maturity.",
    },
)

ComponentTestCaseCoverageInfo = provider(
    doc = """Internal provider carrying test-case-coverage-lock data for a component.

    Returned alongside ComponentInfo by every ``component()`` target, which runs its own
    ``ComponentTestCaseCoverageLockCheck`` build action when ``test_case_coverage_lock_file`` is set.
    ``dependable_element`` consumes ``coverage_lobster_files``; a drifted lock is reported by the
    component verdict test, not by the build. This is an
    implementation detail of the ``component`` / ``dependable_element``
    interaction; do not depend on it from external rules.
    """,
    fields = {
        "coverage_lobster_files": "Depset of the coverage .lobster Files of the lock checks of this component and all nested components.",
        "gtest_lobster_file": "The component's own gtest.lobster File produced by lobster-gtest, checked against the coverage lock.",
        "integration_test_lobster_file": "The gtest.lobster File of the component's own tests (`tests` attribute), or None without component tests. Counts towards the coverage lock like gtest_lobster_file.",
        "test_case_coverage_lock_file": "The committed test_case_coverage.lock.yaml File, or None if no test_case_coverage_lock is declared on the component.",
        "test_specs": "Depset of struct(reference, spec_json) of the test_specification targets that the component's test cases may reference via RecordProperty('test-spec', ...); see UnitInfo.test_specs.",
    },
)

CcDependencyInfo = provider(
    doc = """Provider for collecting transitive dependencies from C/C++ targets.

    This provider aggregates all Labels that a cc_library or cc_binary
    target depends on transitively.
    """,
    fields = {
        "dependencies": "Depset of Labels representing all transitive C/C++ dependencies of a target.",
    },
)

DependableElementInfo = provider(
    doc = """Provider for dependable element metadata.

    Carries the integrity level of a dependable element so that consumers
    (e.g. other dependable elements that list this one in their `deps`)
    can perform integrity-level compatibility checks.

    Allowed values for `integrity_level` are "A", "B", "C", "D" where
    D > C > B > A (D being the highest / most stringent).
    """,
    fields = {
        "integrity_level": "String – one of 'A', 'B', 'C', 'D'.",
        "label": "Label of the public dependable_element target (not its `_index` helper).",
        "maturity": "String – 'release' or 'development'; the dependable element verdict maturity.",
    },
)

ArchitecturalDesignInfo = provider(
    doc = "Provider for architectural design artifacts including parsed design metadata.",
    fields = {
        "static": "Depset of FlatBuffers binaries for static architecture diagrams (component/package diagrams only -- see UnitDesignInfo.static for class diagrams)",
        "dynamic": "Depset of FlatBuffers binaries for dynamic architecture diagrams (sequence diagrams, activity diagrams, etc.)",
        "public_api": "Depset of FlatBuffers binaries for public API diagrams (class diagrams, etc.)",
        "internal_api": "Depset of FlatBuffers binaries for internal API diagrams (class diagrams, etc.)",
        "view_root_indexes": "Dict mapping view name ('static', 'dynamic', 'public_api', 'internal_api') to that view's single top-level toctree-entry File (see emit_view_navigation's root_index), or None for views with no navigable files.",
        "name": "Name of the architectural design target",
        "maturity": "String – 'release' or 'development'. A release dependable_element rejects 'development' designs.",
        "public_api_lobster_files": "Depset of .lobster traceability files of the ScoreReq.ApiMethod records generated from public_api class diagrams.",
        "validation_logs": "Deprecated, always empty: architectural-design validation runs as a test. Will be removed in 4.0.0.",
    },
)

UnitDesignInfo = provider(
    doc = "Provider for unit design artifacts including parsed design metadata.",
    fields = {
        "static": "Depset of FlatBuffers binaries for static unit design diagrams (class diagrams, etc.)",
        "dynamic": "Depset of FlatBuffers binaries for dynamic unit design diagrams (sequence diagrams, etc.)",
        "name": "Name of the unit design target",
        "maturity": "String – 'release' or 'development'. A release dependable_element rejects 'development' unit designs.",
    },
)

DependabilityAnalysisInfo = provider(
    doc = """Provider for dependability analysis artifacts.

    Aggregates sub-analyses:
      * **safety_analysis**   – safety_analysis rule targets (FM + assessments + optional root causes).
      * **security_analysis** – security analysis targets (placeholder).
    """,
    fields = {
        "safety_analysis": "Deprecated, unused by the rules; removal in 4.0.0. Depset of output files from safety_analysis targets.",
        "security_analysis": "Deprecated, unused by the rules; removal in 4.0.0. Depset of output files from security analysis targets.",
        "dfa": "Deprecated, unused by the rules; removal in 4.0.0. Depset of DFA documentation files (placeholder).",
        "arch_design": "ArchitecturalDesignInfo of the linked architectural design, or None.",
        "name": "Name of the dependability analysis target.",
        "lobster_files": "Dict mapping canonical lobster file names to lists of File objects collected from all sub-analyses (FM, RC, assessments); the dependable_element traces them.",
        "aou_targets": "List of the assumptions_of_use Targets consumed by the safety_analysis targets, deduplicated by label.",
        "safety_analyses": "List of struct(label, maturity) of the safety_analysis targets providing SafetyAnalysisInfo.",
        "maturity": "Deprecated, unused by the rules; removal in 4.0.0. The deprecated maturity attribute.",
    },
)

DependableElementLobsterInfo = provider(
    doc = """Provider carrying the lobster traceability report produced by a dependable element.

    Exposed so the main dependable_element test rule can pick up the already-built
    report and wire it into the test executable without running lobster a second time.
    """,
    fields = {
        "lobster_report": "The lobster report JSON File object, or None when no traceability data is available.",
        "lobster_html_report": "The lobster HTML report File object, or None when no traceability data is available.",
        "lobster_rst_dir": "The lobster multi-page RST report TreeArtifact (directory), or None when no traceability data is available.",
    },
)

SphinxIndexFileInfo = provider(
    doc = "Provider carrying the single index.rst file for a Sphinx documentation module.",
    fields = {
        "index_file": "File – the index.rst file to use as the Sphinx master document.",
    },
)

SphinxModuleInfo = provider(
    doc = "Provider for Sphinx HTML module documentation",
    fields = {
        "html_dir": "Directory containing this module's HTML, merged with its " +
                    "transitive dependencies (what sphinx_html_merge.py produces).",
        "own_html_dir": "Directory containing only this module's own HTML, before " +
                        "any dependency is merged in. What the flat merge (see " +
                        "transitive_modules) copies from — each transitive module " +
                        "contributes its own_html_dir, never another module's " +
                        "already-merged html_dir, so a diamond dependency doesn't " +
                        "get copied once per path to it.",
        "transitive_modules": "Depset of struct(path, own_html_dir), one entry per " +
                              "module transitively required by this one, including " +
                              "this module itself. path is <repo>/<package>/<name> " +
                              "of the module label (<repo> is _main for the main " +
                              "repository), the module's directory in the merged " +
                              "site. Self-inclusive union: each dep's " +
                              "own transitive_modules already contains itself, so " +
                              "unioning deps' depsets yields the full flat closure " +
                              "without this module needing to add each dep " +
                              "individually on top.",
    },
)

SphinxNeedsInfo = provider(
    doc = "Provider for sphinx-needs info",
    fields = {
        "needs_json_file": "Direct needs.json file for this module",
        "needs_json_files": "Depset of needs.json files including transitive dependencies",
        "needs_modules": "Depset of struct(path, needs_json_file), one entry per " +
                         "module transitively required by this one, including this " +
                         "module itself. path is the module label path, see " +
                         "SphinxModuleInfo.transitive_modules. Self-inclusive union, " +
                         "same shape/rationale " +
                         "as SphinxModuleInfo.transitive_modules -- used to build " +
                         "needs_external_needs.json from the full transitive closure " +
                         "(direct deps only would miss a need defined more than one " +
                         "hop away), with base_url = <path> truthful for every " +
                         "entry only because the HTML merge is flat.",
    },
)
FilteredExecpathInfo = provider(
    doc = """Provider for resolved filtered execpath targets.
    Produced by the filter_execpath rule, this provider carries a resolved
    Sphinx argument (flag=path) computed at analysis time from a target's output
    files. Currently used to pass the location of Doxygen XML output to Breathe via a Sphinx
    option.
    """,
    fields = {
        "flag": "String – the Sphinx -D flag prefix (e.g. '-Dbreathe_projects.com').",
        "resolved_path": "String – the resolved path suffix (after /bin/) to the matched output.",
        "arg": "String – the fully formed argument: flag=resolved_path.",
        "matched_file": "File – the matched output file from the target.",
    },
)

TestSpecificationInfo = provider(
    doc = "Provider for a formal RST test specification (see the test_specification rule).",
    fields = {
        "src": "The RST source File of the test specification.",
        "spec_json": "The validated, normalized JSON File (ref, aliases, goal, focus, steps) consumed by the test case coverage runners.",
    },
)
