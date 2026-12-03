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

load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "assumed_system_requirements",
    "component_requirements",
    "feature_requirements",
)
load("@trlc//:trlc.bzl", "trlc_specification")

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
