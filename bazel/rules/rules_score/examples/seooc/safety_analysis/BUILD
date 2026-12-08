# *******************************************************************************
# Copyright (c) 2024 Contributors to the Eclipse Foundation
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
    "failure_modes",
    "safety_analysis",
)

#  FTA

filegroup(
    name = "sample_fta",
    srcs = [
        "sample_fta.puml",
        "sample_fta2.puml",
    ],
    visibility = ["//visibility:public"],
)

failure_modes(
    name = "sample_failure_modes",
    srcs = ["sample_safety_analysis_failure_modes.trlc"],
    deps = ["//design:sample_seooc_design"],
)

# The failure modes with the assessments of their root causes. The diagrams
# generate the root causes; the assessments reference them as
# `sample_safety_analysis_fta.<RootCause>`. The AoUs in `safety_measures` are
# the measures the assessments may list.
safety_analysis(
    name = "sample_safety_analysis",
    srcs = [":sample_fta"],
    assessments = ["sample_safety_analysis_assessments.trlc"],
    failure_modes = [":sample_failure_modes"],
    fta_package = "sample_safety_analysis_fta",
    safety_measures = ["//docs:sample_aous"],
    visibility = ["//visibility:public"],
)
