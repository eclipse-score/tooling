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
"""TL2 tests of the safety_analysis and fault_trees analysis contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "AnalysisInfo",
    "FaultTreesInfo",
    "SafetyAnalysisProviderInfo",
)
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "assumptions_of_use",
    "component_requirements",
    "failure_modes",
    "fault_trees",
    "safety_analysis",
)
load("@trlc//:trlc.bzl", "trlc_specification")
load("//lib:analysis.bzl", "argv_of", "file_content", "inputs_of")

_ASSEMBLER = "Action"
_FM_SRC = Label("//:fixtures/aou_root_cause/failure_modes.trlc")
_FTA_SRC = Label("//:fixtures/aou_root_cause/fta.puml")
_AOU_SRC = Label("//:fixtures/aou_root_cause/aou.trlc")
_COMP_REQ_SRC = Label("//:fixtures/comp_req_measure/comp_req.trlc")
_ASSESSMENTS_SRC = Label("//:fixtures/comp_req_measure/assessments.trlc")
_EXTRA_RSL = Label("//fixtures/spec_extras:extra_model.rsl")
_EXTRA_REQS = Label("//fixtures/spec_extras:project_requirements.trlc")

def _flag_values(argv, flag):
    """Values following `flag` up to the next `--` option."""
    if flag not in argv:
        return []
    values = []
    for arg in argv[argv.index(flag) + 1:]:
        if arg.startswith("--"):
            break
        values.append(arg)
    return values

def _basenames(paths):
    return [p.split("/")[-1] for p in paths]

def _assembler_flag(env, target, flag):
    return _basenames(_flag_values(argv_of(env, target, _ASSEMBLER, "safety_analysis.rst"), flag))

def _fixture_fault_trees(name):
    """failure_modes plus fault_trees over the shared AoU root-cause fixture."""
    util.helper_target(failure_modes, name = name + "_failure_modes", srcs = [_FM_SRC])
    util.helper_target(
        fault_trees,
        name = name + "_fault_trees",
        srcs = [_FTA_SRC],
        fta_package = "AouRootCauseFta",
        deps = [":" + name + "_failure_modes"],
    )
    return struct(failure_modes = ":" + name + "_failure_modes", fault_trees = ":" + name + "_fault_trees")

def _measure_deps_are_context_only_impl(env, target):
    env.expect.that_collection(_assembler_flag(env, target, "--safetymeasures")).contains_exactly(["comp_req.trlc"])
    env.expect.that_collection(_assembler_flag(env, target, "--assessments")).contains_exactly(["assessments.trlc"])
    env.expect.that_collection(_assembler_flag(env, target, "--dep-files")).contains_exactly(
        ["score_requirements_model.rsl", "aou.trlc"],
    )
    lobster_files = target[AnalysisInfo].lobster_files
    env.expect.that_collection(lobster_files.keys()).contains_exactly(
        ["fta_root_causes.lobster", "failuremodes.lobster", "assessments.lobster"],
    )
    assessments_lobster = target.label.name + ".lobster"
    env.expect.that_str(lobster_files["assessments.lobster"].basename).equals(assessments_lobster)

    # aou.trlc only resolves references: it is a dep file, not a --safetymeasures file.
    extraction_inputs = inputs_of(env, target, "Action", assessments_lobster)
    env.expect.that_collection(
        [f.basename for f in extraction_inputs if f.extension in ["trlc", "rsl"]],
    ).contains_exactly(
        ["assessments.trlc", "fta_events.trlc", "failure_modes.trlc", "comp_req.trlc", "aou.trlc", "score_requirements_model.rsl"],
    )
    env.expect.that_collection(target[SafetyAnalysisProviderInfo].aou_targets).contains_exactly([])

def _measure_deps_are_context_only_test(name):
    trees = _fixture_fault_trees(name)
    util.helper_target(assumptions_of_use, name = name + "_aous", srcs = [_AOU_SRC])
    util.helper_target(
        component_requirements,
        name = name + "_comp_req",
        srcs = [_COMP_REQ_SRC],
        deps = [":" + name + "_aous"],
    )
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        assessments = [_ASSESSMENTS_SRC],
        failure_modes = [trees.failure_modes],
        fault_trees = trees.fault_trees,
        safety_measures = [":" + name + "_comp_req"],
    )
    analysis_test(name = name, impl = _measure_deps_are_context_only_impl, target = ":" + name + "_sa")

def _measure_spec_is_merged_impl(env, target):
    env.expect.that_collection(_assembler_flag(env, target, "--safetymeasures")).contains_exactly(
        ["project_requirements.trlc"],
    )
    env.expect.that_collection(_assembler_flag(env, target, "--dep-files")).contains_exactly(
        ["score_requirements_model.rsl", "extra_model.rsl"],
    )

def _measure_spec_is_merged_test(name):
    trees = _fixture_fault_trees(name)
    util.helper_target(trlc_specification, name = name + "_extra_spec", srcs = [_EXTRA_RSL])
    util.helper_target(
        component_requirements,
        name = name + "_comp_req",
        srcs = [_EXTRA_REQS],
        spec = [":" + name + "_extra_spec"],
    )
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        failure_modes = [trees.failure_modes],
        fault_trees = trees.fault_trees,
        safety_measures = [":" + name + "_comp_req"],
    )
    analysis_test(name = name, impl = _measure_spec_is_merged_impl, target = ":" + name + "_sa")

def _fta_default_package_impl(env, target):
    expected = "{}__{}_fta".format(target.label.package.replace("/", "_"), target.label.name)
    env.expect.that_str(target[FaultTreesInfo].fta_package).equals(expected)
    env.expect.that_str(file_content(env, target, "fta_events.trlc")).equals("// no root cause diagrams\npackage {}\n".format(expected))

def _fta_default_package_test(name):
    util.helper_target(fault_trees, name = name + "_fault_trees")
    analysis_test(name = name, impl = _fta_default_package_impl, target = ":" + name + "_fault_trees")

def safety_analysis_test_suite(name):
    """Registers the safety_analysis analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _measure_deps_are_context_only_test,
            _measure_spec_is_merged_test,
            _fta_default_package_test,
        ],
    )
