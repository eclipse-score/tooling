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
"""TL1 tests of the requirement collection helpers in requirement_sources.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("@trlc//:trlc.bzl", "TrlcProviderInfo")
load(
    "//bazel/rules/rules_score:providers.bzl",
    "AssumedSystemRequirementsInfo",
    "ComponentRequirementsInfo",
    "FeatureRequirementsInfo",
)
load(
    "//bazel/rules/rules_score/private:requirement_sources.bzl",
    "assumed_system_srcs",
    "collect_requirement_sources",
    "collect_trlc_files",
)

# Targets are dicts keyed by provider, which supports the `P in target` and `target[P]` access of rules.
def _comp(*srcs):
    return {ComponentRequirementsInfo: ComponentRequirementsInfo(srcs = depset(srcs), name = "c")}

def _feat(srcs, asr_srcs = ()):
    return {FeatureRequirementsInfo: FeatureRequirementsInfo(srcs = depset(srcs), assumed_system_srcs = depset(asr_srcs), name = "f")}

def _asr(*srcs):
    return {AssumedSystemRequirementsInfo: AssumedSystemRequirementsInfo(srcs = depset(srcs), name = "a")}

def _trlc(spec, reqs, deps):
    return {TrlcProviderInfo: TrlcProviderInfo(spec = depset(spec), reqs = depset(reqs), deps = depset(deps))}

def _flat(depsets):
    return [f for d in depsets for f in d.to_list()]

def requirement_sources_test_suite(name):
    """Defines loading-phase tests for the requirement collection helpers.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    sources = collect_requirement_sources([])
    loadingtest.equals(env, "sources_empty", ([], [], []), (sources.component, sources.feature, sources.assumed_system))

    sources = collect_requirement_sources([_comp("c1"), _feat(["f1"], ["a_of_f1"]), _asr("a1"), _comp("c2")])
    loadingtest.equals(env, "sources_component", ["c1", "c2"], _flat(sources.component))
    loadingtest.equals(env, "sources_feature", ["f1"], _flat(sources.feature))
    loadingtest.equals(env, "sources_assumed_system_in_target_order", ["a_of_f1", "a1"], _flat(sources.assumed_system))

    # Dispatch is not exclusive: a target with several providers contributes to each level.
    both = dict(_feat(["f1"]))
    both.update(_asr("a1"))
    sources = collect_requirement_sources([both])
    loadingtest.equals(env, "sources_multi_provider_feature", ["f1"], _flat(sources.feature))
    loadingtest.equals(env, "sources_multi_provider_asr", ["a1"], _flat(sources.assumed_system))

    legacy_feature = {FeatureRequirementsInfo: FeatureRequirementsInfo(srcs = depset(["f1"]), name = "f")}
    sources = collect_requirement_sources([legacy_feature])
    loadingtest.equals(env, "sources_feature_without_assumed_system_field", (["f1"], []), (_flat(sources.feature), _flat(sources.assumed_system)))

    sources = collect_requirement_sources([{}])
    loadingtest.equals(env, "sources_unrelated_target", ([], [], []), (sources.component, sources.feature, sources.assumed_system))

    trlc = collect_trlc_files([_trlc(["s1"], ["r1"], ["d1"]), {}, _trlc(["s2"], ["r2"], ["d2"])])
    loadingtest.equals(env, "trlc_order_spec_reqs_deps", ["s1", "r1", "d1", "s2", "r2", "d2"], _flat(trlc))
    loadingtest.equals(env, "trlc_empty", [], collect_trlc_files([_comp("c1")]))

    loadingtest.equals(
        env,
        "assumed_system_srcs_asr_first_then_feature",
        ["a1", "a_of_f1"],
        assumed_system_srcs([_feat(["f1"], ["a_of_f1"]), _asr("a1"), _comp("c1")]).to_list(),
    )
    loadingtest.equals(env, "assumed_system_srcs_empty", [], assumed_system_srcs([]).to_list())
