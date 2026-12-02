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
"""TL2 tests of test_specification and its wiring into the coverage lock check (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "SphinxSourcesInfo",
    "TestSpecificationInfo",
)
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "test_specification",
    "unit",
)
load("//lib:analysis.bzl", "file_content", "find_action", "flag_value", "output_path")
load("//lib:fixtures.bzl", "fixture_component", "fixture_dependable_element")

_SPEC_SRC = Label("//analysis/test_specification:spec.rst")
_SPEC_PATH = _SPEC_SRC.package + "/" + _SPEC_SRC.name

def _repo_relative(label):
    return "//{}:{}".format(label.package, label.name)

def _action_impl(env, target):
    info = target[TestSpecificationInfo]
    spec_json = info.spec_json
    action = find_action(env, target, "TestSpecificationCheck", spec_json.basename)
    if action == None:
        return
    argv = action.argv
    env.expect.that_str(flag_value(argv, "--src")).equals(_SPEC_PATH)
    env.expect.that_str(flag_value(argv, "--ref")).equals(_repo_relative(target.label))
    env.expect.that_str(flag_value(argv, "--alias")).equals(_repo_relative(_SPEC_SRC))
    env.expect.that_str(flag_value(argv, "--out")).equals(spec_json.path)
    env.expect.that_collection([f.short_path for f in action.inputs.to_list()]).contains(_SPEC_PATH)

    env.expect.that_str(spec_json.basename).equals(target.label.name + ".test_spec.json")
    env.expect.that_str(info.src.short_path).equals(_SPEC_PATH)
    env.expect.that_collection(target[DefaultInfo].files.to_list()).contains_exactly([spec_json])
    env.expect.that_collection(target[OutputGroupInfo]._validation.to_list()).contains_exactly([spec_json])
    sphinx = target[SphinxSourcesInfo]
    env.expect.that_collection(sphinx.srcs.to_list()).contains_exactly([info.src])
    env.expect.that_collection(sphinx.deps.to_list()).contains_exactly([info.src])

def _action_test(name):
    util.helper_target(test_specification, name = name + "_spec", src = _SPEC_SRC)
    analysis_test(name = name, impl = _action_impl, target = ":" + name + "_spec")

def _coverage_check_consumes_specs_impl(env, target):
    prefix = target.label.name[:-len("_de_index")]
    spec = target.label.same_package_label(prefix + "_spec")
    component = prefix + "_component"
    spec_short_path = "{}/{}.test_spec.json".format(spec.package, spec.name)

    action = find_action(env, target, "ComponentTestCaseCoverageLockCheck")
    if action == None:
        return
    spec_inputs = [f for f in action.inputs.to_list() if f.short_path == spec_short_path]
    env.expect.that_collection([f.short_path for f in spec_inputs]).contains_exactly([spec_short_path])
    if len(spec_inputs) != 1:
        return

    manifest = component + ".spec_manifest.txt"
    env.expect.that_str(action.env.get("TEST_CASE_COVERAGE_SPEC_MANIFEST")).equals(
        output_path(env, target, "FileWrite", manifest),
    )
    env.expect.that_str(file_content(env, target, manifest)).equals(
        "{}\t{}\n".format(spec_inputs[0].path, _repo_relative(spec)),
    )

def _coverage_check_consumes_specs_test(name):
    util.helper_target(test_specification, name = name + "_spec", src = _SPEC_SRC)
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [],
        implementation = [],
        tests = [],
        test_specs = [":" + name + "_spec"],
    )
    component = fixture_component(name + "_component", components = [":" + name + "_unit"], with_coverage_lock = True)
    subject = fixture_dependable_element(name + "_de", components = [component])
    analysis_test(name = name, impl = _coverage_check_consumes_specs_impl, target = subject)

def test_specification_test_suite(name):
    """Registers the test_specification analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _action_test,
            _coverage_check_consumes_specs_test,
        ],
    )
