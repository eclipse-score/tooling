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

load("@rules_shell//shell:sh_test.bzl", "sh_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "assumed_system_requirements",
    "assumptions_of_use",
    "component_requirements",
    "failure_modes",
    "feature_requirements",
)
load("@trlc//:trlc.bzl", "trlc_requirements_test", "trlc_specification")
load("//lib:artifacts.bzl", "verdict_executable_rule")

package(default_visibility = ["//visibility:public"])

trlc_specification(
    name = "extra_spec_fixture",
    srcs = ["multi_spec/extra_model.rsl"],
)

assumed_system_requirements(
    name = "asr_multi_spec",
    srcs = ["multi_spec/assumed_system_requirements.trlc"],
    spec = [":extra_spec_fixture"],
)

filegroup(
    name = "asr_multi_spec_files",
    testonly = True,
    srcs = [":asr_multi_spec"],
)

trlc_requirements_test(
    name = "asr_external_trlc_test",
    reqs = [":asr_multi_spec_files"],
)

feature_requirements(
    name = "feat_req_multi_spec",
    srcs = ["multi_spec/feature_requirements.trlc"],
    spec = [":extra_spec_fixture"],
    deps = [":asr_multi_spec"],
)

component_requirements(
    name = "comp_req_multi_spec",
    srcs = ["multi_spec/component_requirements.trlc"],
    spec = [":extra_spec_fixture"],
    deps = [
        ":asr_multi_spec",
        ":feat_req_multi_spec",
    ],
)

# Verify that the extra schema is reachable from a requirements target.
assumed_system_requirements(
    name = "asr_multi_spec_inttest",
    srcs = ["multi_spec/multi_spec.trlc"],
    spec = [":extra_spec_fixture"],
)

assumptions_of_use(
    name = "aou_verdict",
    srcs = ["//:fixtures/aou_root_cause/aou.trlc"],
)

failure_modes(
    name = "failure_modes_verdict",
    srcs = ["//:fixtures/aou_root_cause/failure_modes.trlc"],
    deps = ["//:arch_design_public_api_example"],
)

assumed_system_requirements(
    name = "invalid_asr",
    srcs = ["invalid_asr.trlc"],
    tags = ["manual"],
)

verdict_executable_rule(
    name = "invalid_asr_verdict",
    testonly = True,
    src = ":invalid_asr",
)

verdict_executable_rule(
    name = "asr_multi_spec_verdict",
    testonly = True,
    src = ":asr_multi_spec",
)

sh_test(
    name = "invalid_requirements_test",
    srcs = ["check_verifier_failure.sh"],
    args = [
        "invalid_asr.trlc",
        "integer",
        "$(rootpath :invalid_asr_verdict)",
    ],
    data = [":invalid_asr_verdict"],
)

sh_test(
    name = "verifier_test_args_test",
    srcs = ["check_verifier_failure.sh"],
    args = [
        "unrecognized",
        "--invalid-test-arg",
        "$(rootpath :asr_multi_spec_verdict)",
        "--invalid-test-arg",
    ],
    data = [":asr_multi_spec_verdict"],
)
