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

load("@bazel_skylib//rules:diff_test.bzl", "diff_test")
load("@rules_cc//cc:defs.bzl", "cc_library", "cc_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "assumed_system_requirements",
    "assumptions_of_use",
    "component",
    "component_requirements",
    "dependability_analysis",
    "dependable_element",
    "failure_modes",
    "fault_trees",
    "feature_requirements",
    "safety_analysis",
    "test_specification",
    "unit",
    "unit_design",
)
load("@score_tooling//bazel/rules/rules_score:sphinx_toolchain.bzl", "score_sphinx_toolchain")
load("@score_tooling//cpp/libclang:libclang_toolchain.bzl", "libclang_toolchain")

package(default_visibility = ["//visibility:public"])

# ============================================================================
# Sphinx Toolchain — uses score_docs_as_code so score_metamodel is importable
# ============================================================================

exports_files([
    "template/conf.template.py",
])

score_sphinx_toolchain(
    name = "score_toolchain",
    conf_template = "//:template/conf.template.py",
    deps = [
        "@score_docs_as_code//src:plantuml_for_python",
        "@score_docs_as_code//src/extensions/score_sphinx_bundle",
        "@score_tooling//bazel/rules/rules_score:bazel_sphinx_needs",
        "@score_tooling//bazel/rules/rules_score:score_theme",
        "@score_tooling//bazel/rules/rules_score:sphinx_module_ext",
        "@score_tooling//plantuml/sphinx/clickable_plantuml",
        "@trlc//tools/sphinx/extensions/trlc",
    ],
)

# ============================================================================
# libclang Toolchain — this integrating repo supplies its own libclang/C++
# toolchain for the score libclang-based C/C++ parser.
# ============================================================================
libclang_toolchain(
    name = "test_libclang",
    cc_toolchain = "@llvm_toolchain//:cc-clang-x86_64-linux",
    libclang = "@llvm_toolchain_llvm//:lib/libclang.so",
)

toolchain(
    name = "test_libclang_toolchain",
    toolchain = ":test_libclang",
    toolchain_type = "@score_tooling//cpp/libclang:libclang_toolchain_type",
)

# ============================================================================
# Test Fixtures - Module Definitions
# ============================================================================

# Test 3: SEooC (Safety Element out of Context) Module
# Tests the score_component macro with S-CORE process artifacts

# - Feature Requirements:     wp__requirements_feat
assumed_system_requirements(
    name = "asr_trlc",
    srcs = ["fixtures/seooc_test/assumed_system_requirements.trlc"],
    tags = ["manual"],
)

feature_requirements(
    name = "feat_req",
    srcs = ["fixtures/seooc_test/feature_requirements.trlc"],
    tags = ["manual"],
    deps = [":asr_trlc"],
)

# - Component Requirements:   wp__requirements_comp
component_requirements(
    name = "comp_req",
    srcs = ["fixtures/seooc_test/component_requirements.trlc"],
    tags = ["manual"],
    deps = [
        ":asr_trlc",
        ":feat_req",
    ],
)

# - Assumptions of Use:       wp__requirements_comp_aou
# (AoUs reach a dependable_element as `safety_measures` of its safety_analysis; see
# :aou_root_cause_aous.)

# - Architecture Design:      wp__component_arch
architectural_design(
    name = "arch_design",
    dynamic = ["fixtures/seooc_test/dynamic_architecture.rst"],
    static = [
        "fixtures/seooc_test_lib.puml",
        "fixtures/seooc_test/static_architecture.rst",
    ],
)

# - Safety Analysis (DFA):    wp__sw_component_dfa
# - Safety Analysis (FMEA):   wp__sw_component_safety_analysis
dependability_analysis(
    name = "dependability_analysis_target",
    arch_design = ":arch_design",
    dfa = ["fixtures/seooc_test/dfa.rst"],
    safety_analysis = [":samplelibrary_safety_analysis"],
    tags = ["manual"],
)

fault_trees(
    name = "samplelibrary_fault_trees",
    # TODO: add failure modes and root causes here
    # srcs = [],
    # deps = [],
)

safety_analysis(
    name = "samplelibrary_safety_analysis",
    # TODO: add failure modes, assessments and safety measures here
    # failure_modes = [],
    # assessments = [],
    # safety_measures = [], # AoUs, component requirements
    fault_trees = ":samplelibrary_fault_trees",
)

# Live example of clickable_plantuml's "public API" linking chain: an
# interface bound to a unit in the *static* architecture (public_api_overview.puml,
# a component diagram) references `PublicInterface`, and public_api_detail.puml
# (also a component-style diagram, passed via architectural_design's
# `public_api` attribute, which also feeds FMEA/safety-analysis traceability -
# mirrors examples/seooc/design/public_api.puml) defines it. Both share the
# FQN `package_pub.PublicInterface`. The rendered links are checked in
# //artifacts/dependable_element:public_api_example_link_json_test.
architectural_design(
    name = "arch_design_public_api_example",
    package = "package_pub_api",
    public_api = ["fixtures/clickable_example/public_api_detail.puml"],
    static = ["fixtures/clickable_example/public_api_overview.puml"],
)

# public_api items must be referenced by a FailureMode in the SEooC's own
# safety analysis (unlike static/dynamic/internal_api) - the shared
# dependability_analysis_target/samplelibrary_safety_analysis fixture used by
# other targets in this file is deliberately empty, so this scenario gets its
# own minimal safety analysis that traces to "package_pub.PublicInterface".
failure_modes(
    name = "public_api_example_failure_modes",
    srcs = ["fixtures/clickable_example/public_api_failure_modes.trlc"],
    tags = ["manual"],
    deps = [":arch_design_public_api_example"],
)

fault_trees(
    name = "public_api_example_fault_trees",
    srcs = ["fixtures/clickable_example/public_api_fta.puml"],
    deps = [":public_api_example_failure_modes"],
)

safety_analysis(
    name = "public_api_example_safety_analysis",
    failure_modes = [":public_api_example_failure_modes"],
    fault_trees = ":public_api_example_fault_trees",
    # Incomplete on purpose.
    maturity = "development",
)

dependability_analysis(
    name = "public_api_example_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":public_api_example_safety_analysis"],
    tags = ["manual"],
)

# Regression fixture: an own AoU assessing a generated fault-tree root cause
# (`AouRootCauseFta.UserProvidedWrongConfiguration`). The assessment names the
# root cause and the AoU; passing the AoU target as `safety_measures` makes
# the AoU a measure of the analysis.
failure_modes(
    name = "aou_root_cause_failure_modes",
    srcs = ["fixtures/aou_root_cause/failure_modes.trlc"],
    tags = ["manual"],
    deps = [":arch_design_public_api_example"],
)

fault_trees(
    name = "aou_root_cause_fault_trees",
    srcs = ["fixtures/aou_root_cause/fta.puml"],
    fta_package = "AouRootCauseFta",
    deps = [":aou_root_cause_failure_modes"],
)

assumptions_of_use(
    name = "aou_root_cause_aous",
    srcs = ["fixtures/aou_root_cause/aou.trlc"],
    tags = ["manual"],
)

safety_analysis(
    name = "aou_root_cause_safety_analysis",
    assessments = ["fixtures/aou_root_cause/assessments.trlc"],
    failure_modes = [":aou_root_cause_failure_modes"],
    fault_trees = ":aou_root_cause_fault_trees",
    safety_measures = [":aou_root_cause_aous"],
)

dependability_analysis(
    name = "aou_root_cause_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":aou_root_cause_safety_analysis"],
    tags = ["manual"],
)

# A component requirement measure derives from the received AoU held in its
# deps; the AoU is only used to resolve the reference, it is not a measure of
# the analysis.
component_requirements(
    name = "comp_req_measure_reqs",
    srcs = ["fixtures/comp_req_measure/comp_req.trlc"],
    tags = ["manual"],
    deps = [":aou_root_cause_aous"],
)

safety_analysis(
    name = "comp_req_measure_safety_analysis",
    assessments = ["fixtures/comp_req_measure/assessments.trlc"],
    failure_modes = [":aou_root_cause_failure_modes"],
    fault_trees = ":aou_root_cause_fault_trees",
    safety_measures = [":comp_req_measure_reqs"],
)

# ============================================================================
# Test Fixtures - Unit, Component, and Dependable Element
# ============================================================================

# Mock implementation targets with dummy functions
cc_library(
    name = "mock_lib1",
    srcs = ["fixtures/mock_lib1.cc"],
)

cc_library(
    name = "mock_lib2",
    srcs = ["fixtures/mock_lib2.cc"],
)

cc_test(
    name = "test_unit_tests",
    testonly = True,
    srcs = ["fixtures/test_unit_test.cc"],
    tags = ["manual"],
    deps = [
        ":mock_lib1",
        ":mock_lib2",
        "@googletest//:gtest_main",
    ],
)

# Test Unit Design
unit_design(
    name = "test_unit_design",
    dynamic = ["fixtures/seooc_test/dynamic_architecture.rst"],
    static = ["fixtures/seooc_test/static_architecture.rst"],
)

# Formal RST test specification, referenced by test_unit
test_specification(
    name = "test_spec_sample",
    src = "fixtures/test_specification/sample_spec.rst",
)

# Test Unit
unit(
    name = "test_unit",
    testonly = True,
    scope = ["//:mock_lib1"],
    test_specs = [":test_spec_sample"],
    tests = [":test_unit_tests"],
    unit_design = [":test_unit_design"],
    implementation = [
        ":mock_lib1",
        ":mock_lib2",
    ],
)

cc_test(
    name = "test_binary_unit_tests",
    testonly = True,
    srcs = ["fixtures/test_binary_unit_test.cc"],
    tags = ["manual"],
    deps = [
        ":mock_lib1",
        ":mock_lib2",
        "@googletest//:gtest_main",
    ],
)

unit(
    name = "test_binary_unit",
    testonly = True,
    tests = [":test_binary_unit_tests"],
    unit_design = [":test_unit_design"],
    implementation = [
        ":mock_lib1",
        ":mock_lib2",
    ],
)

# Test Component
component(
    name = "test_component",
    testonly = True,
    components = [
        ":test_unit",
        "test_binary_unit",
    ],
    requirements = [
        ":comp_req",
        ":feat_req",
    ],
    tags = ["manual"],
    tests = [],  # Empty for testing
)

# The AoUs of a dependable_element are the `safety_measures` of its safety analyses.
dependable_element(
    name = "aou_derived_example_lib",
    architectural_design = [":arch_design_public_api_example"],
    components = [],
    dependability_analysis = [":aou_root_cause_dependability_analysis"],
    integrity_level = "B",
    # The shared public-api fixture reuses `PublicInterface` as reference and definition,
    # which the validator reports as a duplicate id.
    maturity = "development",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

# Diamond: the AoU of aou_derived_example_lib reaches aou_diamond_top directly
# and chain-forwarded through aou_diamond_mid; it is received once.
dependable_element(
    name = "aou_diamond_mid",
    aou_forwarding = "fixtures/aou_root_cause/forwarding.yaml",
    architectural_design = [":arch_design_public_api_example"],
    components = [],
    dependability_analysis = [],
    integrity_level = "B",
    maturity = "development",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [":aou_derived_example_lib"],
)

dependable_element(
    name = "aou_diamond_top",
    architectural_design = [":arch_design_public_api_example"],
    components = [],
    dependability_analysis = [],
    integrity_level = "B",
    maturity = "development",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [
        ":aou_derived_example_lib",
        ":aou_diamond_mid",
    ],
)

# ============================================================================
# Dependable Element Fixtures and CI Report Tests
# ============================================================================

# A release element with an own AoU assessing a root cause: the assessments
# level traces to Root Causes and Assumptions of Use.
dependable_element(
    name = "assessment_release_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":aou_root_cause_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

safety_analysis(
    name = "unassessed_root_cause_safety_analysis",
    failure_modes = [":aou_root_cause_failure_modes"],
    fault_trees = ":aou_root_cause_fault_trees",
    # Incomplete on purpose.
    maturity = "development",
)

dependability_analysis(
    name = "unassessed_root_cause_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":unassessed_root_cause_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "unassessed_root_cause_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":unassessed_root_cause_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

# Verdict fixtures: a public API method without a failure mode, and a failure
# mode without a root cause.
dependability_analysis(
    name = "uncovered_public_api_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":samplelibrary_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "uncovered_public_api_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":uncovered_public_api_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

safety_analysis(
    name = "failure_mode_without_root_cause_safety_analysis",
    failure_modes = [":aou_root_cause_failure_modes"],
    fault_trees = ":samplelibrary_fault_trees",
    # Incomplete on purpose.
    maturity = "development",
)

dependability_analysis(
    name = "failure_mode_without_root_cause_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":failure_mode_without_root_cause_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "failure_mode_without_root_cause_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":failure_mode_without_root_cause_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

safety_analysis(
    name = "unused_aou_safety_analysis",
    assessments = ["fixtures/aou_root_cause/assessments_unused_aou.trlc"],
    failure_modes = [":aou_root_cause_failure_modes"],
    fault_trees = ":aou_root_cause_fault_trees",
    safety_measures = [":aou_root_cause_aous"],
)

dependability_analysis(
    name = "unused_aou_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":unused_aou_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "unused_aou_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":unused_aou_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

safety_analysis(
    name = "stale_measure_version_safety_analysis",
    assessments = ["fixtures/aou_root_cause/assessments_stale_version.trlc"],
    failure_modes = [":aou_root_cause_failure_modes"],
    fault_trees = ":aou_root_cause_fault_trees",
    safety_measures = [":aou_root_cause_aous"],
)

dependability_analysis(
    name = "stale_measure_version_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":stale_measure_version_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "stale_measure_version_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":stale_measure_version_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

safety_analysis(
    name = "asr_measure_safety_analysis",
    srcs = ["fixtures/aou_root_cause/fta.puml"],
    assessments = ["fixtures/aou_root_cause/assessments_asr.trlc"],
    failure_modes = [":aou_root_cause_failure_modes"],
    fta_package = "AouRootCauseFta",
    safety_measures = [":asr_trlc"],
)

dependability_analysis(
    name = "asr_measure_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":asr_measure_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "asr_measure_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":asr_measure_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

safety_analysis(
    name = "stale_asr_measure_safety_analysis",
    srcs = ["fixtures/aou_root_cause/fta.puml"],
    assessments = ["fixtures/aou_root_cause/assessments_asr_stale_version.trlc"],
    failure_modes = [":aou_root_cause_failure_modes"],
    fta_package = "AouRootCauseFta",
    safety_measures = [":asr_trlc"],
)

dependability_analysis(
    name = "stale_asr_measure_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":stale_asr_measure_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "stale_asr_measure_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":test_component"],
    dependability_analysis = [":stale_asr_measure_dependability_analysis"],
    integrity_level = "B",
    maturity = "release",
    requirements = [":feat_req"],
    tags = ["manual"],
    tests = [],
)

# Outer Bazel of this module must match the root workspace.
diff_test(
    name = "bazelversion_in_sync_test",
    file1 = ".bazelversion",
    file2 = "@score_tooling//:.bazelversion",
)
