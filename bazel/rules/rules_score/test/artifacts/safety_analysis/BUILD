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

load("@bazel_skylib//rules:build_test.bzl", "build_test")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "dependability_analysis",
    "failure_modes",
    "fault_trees",
    "safety_analysis",
)
load("@trlc//:trlc.bzl", "trlc_requirements", "trlc_requirements_test")
load("//:lobster_ci_report_test.bzl", "lobster_ci_report_test")
load("//lib:artifacts.bzl", "verdict_result_test")

package(default_visibility = ["//visibility:public"])

failure_modes(
    name = "multi_failure_mode_example_failure_modes",
    srcs = ["multi_failure_mode_failure_modes.trlc"],
    tags = ["manual"],
    deps = ["//:arch_design_public_api_example"],
)

fault_trees(
    name = "multi_failure_mode_example_fault_trees",
    srcs = ["multi_failure_mode_fta.puml"],
    tags = ["manual"],
    deps = [":multi_failure_mode_example_failure_modes"],
)

safety_analysis(
    name = "multi_failure_mode_example_safety_analysis",
    failure_modes = [":multi_failure_mode_example_failure_modes"],
    fault_trees = ":multi_failure_mode_example_fault_trees",
    tags = ["manual"],
)

dependability_analysis(
    name = "multi_failure_mode_example_dependability_analysis",
    arch_design = "//:arch_design_public_api_example",
    safety_analysis = [":multi_failure_mode_example_safety_analysis"],
    tags = ["manual"],
)

# Multi-argument FailureMode links resolve while the analysis is built.
build_test(
    name = "multi_failure_mode_builds",
    targets = [":multi_failure_mode_example_dependability_analysis"],
)

# The action must accept component requirements as safety-analysis measures.
build_test(
    name = "comp_req_measure_builds",
    targets = ["//:comp_req_measure_safety_analysis"],
)

# Full documentation report of the root-package fixtures
# `//:{assessment_release,unassessed_root_cause,asr_measure}_example_lib`.
lobster_ci_report_test(
    name = "assessed_root_cause_ci_report_test",
    index = "//:assessment_release_example_lib_index",
    lacks = ["missing reference to Root Cause Assessments"],
    # The Public API and root-cause items link to the authored diagrams.
    report_contains = [
        "\"file\":\"fixtures/clickable_example/public_api_detail.puml\",\"line\":18",
        "\"file\":\"fixtures/aou_root_cause/fta.puml\",\"line\":20",
    ],
)

lobster_ci_report_test(
    name = "unassessed_root_cause_ci_report_test",
    contains = [
        "fixtures/aou_root_cause/fta.puml:20",
        "missing reference to Root Cause Assessments",
    ],
    expect_ci_failure = True,
    index = "//:unassessed_root_cause_example_lib_index",
)

lobster_ci_report_test(
    name = "asr_measure_ci_report_test",
    index = "//:asr_measure_example_lib_index",
    lacks = ["missing reference to Root Cause Assessments"],
)

# The dependable-element verdict judges root-cause assessment coverage; the fixtures
# are architecture-inconsistent, so only the assessment findings are checked.
verdict_result_test(
    name = "unassessed_root_cause_verdict_test",
    src = "//:unassessed_root_cause_example_lib",
    contains = "fixtures/aou_root_cause/fta\\.puml:20: lobster error: missing reference to Root Cause Assessments",
    expect = "fail",
)

# The verdict judges the public API -> failure mode -> root cause chain.
verdict_result_test(
    name = "uncovered_public_api_verdict_test",
    src = "//:uncovered_public_api_example_lib",
    contains = "fixtures/clickable_example/public_api_detail\\.puml:18: lobster error: missing reference to Failure Modes",
    expect = "fail",
)

verdict_result_test(
    name = "failure_mode_without_root_cause_verdict_test",
    src = "//:failure_mode_without_root_cause_example_lib",
    contains = "fixtures/aou_root_cause/failure_modes\\.trlc:18:22: lobster error: missing reference to Root Causes",
    expect = "fail",
)

# The verdict requires the test case coverage of every component requirement; the
# fixture component sets no `test_case_coverage_lock`.
verdict_result_test(
    name = "missing_test_case_coverage_verdict_test",
    src = "//:assessment_release_example_lib",
    contains = "fixtures/seooc_test/component_requirements\\.trlc:18:18: lobster error: missing reference to Test Case Coverage",
    expect = "fail",
)

verdict_result_test(
    name = "unused_aou_verdict_test",
    src = "//:unused_aou_example_lib",
    contains = "fixtures/aou_root_cause/aou\\.trlc:20:14: lobster error: missing reference to Root Cause Assessments",
    expect = "fail",
)

verdict_result_test(
    name = "stale_asr_measure_verdict_test",
    src = "//:stale_asr_measure_example_lib",
    contains = "fixtures/aou_root_cause/assessments_asr_stale_version\\.trlc:22:30: lobster error: " +
               "tracing destination req TestSEooC.ASR_TEST_001 has version 1 \\(expected 2\\)",
    expect = "fail",
)

verdict_result_test(
    name = "stale_measure_version_verdict_test",
    src = "//:stale_measure_version_example_lib",
    contains = "fixtures/aou_root_cause/assessments_stale_version\\.trlc:22:30: lobster error: " +
               "tracing destination req AouRootCauseAous.ConfigurationIsCorrect has version 1 \\(expected 2\\)",
    expect = "fail",
)

trlc_requirements(
    name = "root_cause_assessment_fixtures",
    srcs = ["root_cause_assessment_fixtures.trlc"],
    spec = ["@score_tooling//bazel/rules/rules_score/trlc/config:score_requirements_model"],
)

trlc_requirements_test(
    name = "root_cause_assessment_types_test",
    reqs = [":root_cause_assessment_fixtures"],
)

# The fault-tree diagram on the safety analysis page links to the failure mode and
# to the root-cause card; both anchors exist on that page.
sh_test(
    name = "fta_failure_mode_link_rendered_test",
    srcs = ["//artifacts/dependable_element:check_clickable_render.sh"],
    args = [
        "$(rootpath //:assessment_release_example_lib_doc)",
        "dependability_analysis/_main/aou_root_cause_safety_analysis/safety_analysis.html",
        "#safety-analysis-aourootcausesafetyanalysis-configurationwrong",
    ],
    data = ["//:assessment_release_example_lib_doc"],
)

sh_test(
    name = "fta_root_cause_link_rendered_test",
    srcs = ["//artifacts/dependable_element:check_clickable_render.sh"],
    args = [
        "$(rootpath //:assessment_release_example_lib_doc)",
        "dependability_analysis/_main/aou_root_cause_safety_analysis/safety_analysis.html",
        "#safety-analysis-aourootcausesafetyanalysis-configurationwrong-root-cause-aourootcausefta-userprovidedwrongconfiguration",
    ],
    data = ["//:assessment_release_example_lib_doc"],
)

# The safety_analysis test itself, run on analyses with a finding.
safety_analysis(
    name = "duplicate_assessment_safety_analysis",
    srcs = ["//:fixtures/aou_root_cause/fta.puml"],
    assessments = ["duplicate_assessments.trlc"],
    failure_modes = [":duplicate_assessment_failure_modes"],
    fta_package = "AouRootCauseFta",
    tags = ["manual"],
)

failure_modes(
    name = "duplicate_assessment_failure_modes",
    srcs = ["//:fixtures/aou_root_cause/failure_modes.trlc"],
    tags = ["manual"],
    deps = ["//:arch_design_public_api_example"],
)

verdict_result_test(
    name = "duplicate_assessment_test",
    src = ":duplicate_assessment_safety_analysis",
    contains = "RootCause AouRootCauseFta.UserProvidedWrongConfiguration is listed by several assessments",
    expect = "fail",
)

failure_modes(
    name = "no_interface_failure_modes",
    srcs = ["no_interface_failure_modes.trlc"],
    tags = ["manual"],
)

safety_analysis(
    name = "no_interface_safety_analysis",
    srcs = ["//:fixtures/aou_root_cause/fta.puml"],
    assessments = ["no_interface_assessments.trlc"],
    failure_modes = [":no_interface_failure_modes"],
    fta_package = "AouRootCauseFta",
    tags = ["manual"],
)

safety_analysis(
    name = "no_interface_development_safety_analysis",
    srcs = ["//:fixtures/aou_root_cause/fta.puml"],
    assessments = ["no_interface_assessments.trlc"],
    failure_modes = [":no_interface_failure_modes"],
    fta_package = "AouRootCauseFta",
    maturity = "development",
    tags = ["manual"],
)

verdict_result_test(
    name = "no_interface_test",
    src = ":no_interface_safety_analysis",
    contains = "FailureMode AouRootCauseSafetyAnalysis.ConfigurationWrong has no interface",
    expect = "fail",
)

verdict_result_test(
    name = "no_interface_development_test",
    src = ":no_interface_development_safety_analysis",
    contains = "FailureMode AouRootCauseSafetyAnalysis.ConfigurationWrong has no interface",
    expect = "pass",
)
