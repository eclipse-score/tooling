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

"""TL2 tests of the *_spn requirement macros (requirements from Sphinx-Needs)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:truth.bzl", "matching")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "AssumedSystemRequirementsInfo",
    "ComponentRequirementsInfo",
    "FeatureRequirementsInfo",
    "SphinxNeedsInfo",
    "SphinxSourcesInfo",
)
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "assumed_system_requirements_spn",
    "component_requirements_spn",
    "fault_trees",
    "feature_requirements_spn",
    "safety_analysis",
)
load("@trlc//:trlc.bzl", "TrlcProviderInfo")
load("//lib:analysis.bzl", "expect_failure_message")

_NEEDS = "//lib:fixtures/needs.json"

def _converter_action(env, target):
    return env.expect.that_target(target).action_named("LobsterSphinxNeeds")

def _expect_spn_target(env, target, provider):
    """Domain provider with the converter output, an RST page and no TRLC."""
    name = target.label.name
    env.expect.that_target(target).has_provider(provider)
    env.expect.that_collection([f.basename for f in target[provider].srcs.to_list()]).contains_exactly(
        [name + "_needs.lobster"],
    )
    env.expect.that_collection([f.basename for f in target[SphinxSourcesInfo].srcs.to_list()]).contains_exactly(
        [name + ".rst"],
    )
    env.expect.that_bool(TrlcProviderInfo in target).equals(False)

def _feature_impl(env, target):
    _expect_spn_target(env, target, FeatureRequirementsInfo)
    action = _converter_action(env, target)
    action.contains_flag_values([
        ("--need-type", "feat_req"),
        ("--satisfied-by", "feat__bits"),
        ("--source-root", "docs"),
    ])

def _feature_test(name):
    util.helper_target(feature_requirements_spn, name = name + "_subject", needs = [_NEEDS], feat_id = "feat__bits")
    analysis_test(name = name, impl = _feature_impl, target = name + "_subject")

def _component_impl(env, target):
    _expect_spn_target(env, target, ComponentRequirementsInfo)
    _converter_action(env, target).contains_flag_values([
        ("--need-type", "comp_req"),
        ("--satisfied-by", "comp__bits"),
    ])

def _component_test(name):
    util.helper_target(component_requirements_spn, name = name + "_subject", needs = [_NEEDS], comp_id = "comp__bits")
    analysis_test(name = name, impl = _component_impl, target = name + "_subject")

def _asr_impl(env, target):
    _expect_spn_target(env, target, AssumedSystemRequirementsInfo)
    _converter_action(env, target).contains_flag_values([("--need-type", "stkh_req")])

    # ActionSubject.argv() formats values as templates, which breaks contains_none_of.
    argv = _converter_action(env, target).actual.argv
    env.expect.that_collection(argv).contains_none_of(["--satisfied-by"])

def _asr_test(name):
    util.helper_target(assumed_system_requirements_spn, name = name + "_subject", needs = [_NEEDS])
    analysis_test(name = name, impl = _asr_impl, target = name + "_subject")

def _needs_json_target_impl(env, target):
    _converter_action(env, target).inputs().contains_predicate(matching.file_basename_equals("needs.json"))

def _needs_json_target_test(name):
    # Stands in for the needs_json_file target of a score_docs_as_code docs().
    util.helper_target(
        native.filegroup,
        name = name + "_needs_json_file",
        srcs = [_NEEDS],
    )
    util.helper_target(
        feature_requirements_spn,
        name = name + "_subject",
        needs = [":" + name + "_needs_json_file"],
        feat_id = "feat__bits",
    )
    analysis_test(name = name, impl = _needs_json_target_impl, target = name + "_subject")

def _image_srcs_impl(env, target):
    env.expect.that_collection(
        [f.basename for f in target[SphinxSourcesInfo].srcs.to_list()],
    ).contains_at_least([target.label.name + ".rst", "arch.svg"])

def _image_srcs_test(name):
    util.helper_target(
        feature_requirements_spn,
        name = name + "_subject",
        needs = [_NEEDS],
        feat_id = "feat__bits",
        image_srcs = ["diagrams/arch.svg"],
    )
    analysis_test(name = name, impl = _image_srcs_impl, target = name + "_subject")

def _docs_bundles_impl(env, target):
    _converter_action(env, target).inputs().contains_predicate(matching.file_basename_equals("needs.json"))

def _docs_bundles_test(name):
    # Stands in for the private needs export of a public docs_bundle target.
    util.helper_target(
        native.filegroup,
        name = name + "_docs.__internal__.needs_local",
        srcs = [_NEEDS],
    )
    util.helper_target(
        component_requirements_spn,
        name = name + "_subject",
        docs_bundles = [":" + name + "_docs"],
        comp_id = "comp__bits",
    )
    analysis_test(name = name, impl = _docs_bundles_impl, target = name + "_subject")

def _docs_macro_test(name):
    util.helper_target(
        component_requirements_spn,
        name = name + "_subject",
        docs_bundles = ["//analysis/requirements_spn:docs"],
        comp_id = "comp__bits",
    )
    analysis_test(name = name, impl = _docs_bundles_impl, target = name + "_subject")

def _safety_measure_rejected_impl(env, target):
    expect_failure_message(env, target, "does not have mandatory providers")

def _deps_impl(env, target):
    env.expect.that_collection(
        [f.basename for f in target[FeatureRequirementsInfo].assumed_system_srcs.to_list()],
    ).contains_exactly([target.label.name.removesuffix("_subject") + "_asr_needs.lobster"])

def _deps_test(name):
    util.helper_target(assumed_system_requirements_spn, name = name + "_asr", needs = [_NEEDS])
    util.helper_target(
        feature_requirements_spn,
        name = name + "_subject",
        needs = [_NEEDS],
        feat_id = "feat__bits",
        deps = [":" + name + "_asr"],
    )
    analysis_test(name = name, impl = _deps_impl, target = name + "_subject")

def _fake_sphinx_module_impl(ctx):
    needs = ctx.file.needs
    return [SphinxNeedsInfo(needs_json_file = needs, needs_json_files = depset([needs]), needs_modules = depset())]

_fake_sphinx_module = rule(
    implementation = _fake_sphinx_module_impl,
    attrs = {"needs": attr.label(allow_single_file = True)},
)

def _sphinx_modules_impl(env, target):
    env.expect.that_target(target).has_provider(ComponentRequirementsInfo)
    _converter_action(env, target).inputs().contains_predicate(matching.file_basename_equals("needs.json"))

def _sphinx_modules_test(name):
    util.helper_target(_fake_sphinx_module, name = name + "_module", needs = _NEEDS)
    util.helper_target(
        component_requirements_spn,
        name = name + "_subject",
        sphinx_modules = [":" + name + "_module"],
        comp_id = "comp__bits",
    )
    analysis_test(name = name, impl = _sphinx_modules_impl, target = name + "_subject")

def _safety_measure_rejected_test(name):
    util.helper_target(component_requirements_spn, name = name + "_comp_req", needs = [_NEEDS], comp_id = "comp__bits")
    util.helper_target(fault_trees, name = name + "_fault_trees")
    util.helper_target(
        safety_analysis,
        name = name + "_subject",
        fault_trees = ":" + name + "_fault_trees",
        safety_measures = [":" + name + "_comp_req"],
    )
    analysis_test(
        name = name,
        impl = _safety_measure_rejected_impl,
        target = name + "_subject",
        expect_failure = True,
    )

def requirements_spn_test_suite(name):
    """Registers the *_spn analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _feature_test,
            _component_test,
            _asr_test,
            _needs_json_target_test,
            _image_srcs_test,
            _docs_bundles_test,
            _docs_macro_test,
            _deps_test,
            _sphinx_modules_test,
            _safety_measure_rejected_test,
        ],
    )
