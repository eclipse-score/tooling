# *****************************************************************************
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
# *****************************************************************************
"""TL2 tests of the unit_design diagram rendering contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "unit_design")
load("//lib:analysis.bzl", "file_write_json")

_DIAGRAM = Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")

def _render_policy_impl(env, target, expected):
    spec = file_write_json(env, target, "static.json")
    env.expect.that_bool(spec["warn_only"]).equals(expected)
    env.expect.that_collection(
        [file.basename for file in target[OutputGroupInfo].sarif.to_list()],
    ).contains_exactly(["static.sarif", "static_render.sarif"])

def _release_render_policy_impl(env, target):
    _render_policy_impl(env, target, False)

def _development_render_policy_impl(env, target):
    _render_policy_impl(env, target, True)

def _release_render_policy_test(name):
    util.helper_target(unit_design, name = name + "_design", static = [_DIAGRAM])
    analysis_test(name = name, impl = _release_render_policy_impl, target = ":" + name + "_design")

def _development_render_policy_test(name):
    util.helper_target(
        unit_design,
        name = name + "_design",
        static = [_DIAGRAM],
        maturity = "development",
    )
    analysis_test(name = name, impl = _development_render_policy_impl, target = ":" + name + "_design")

def unit_design_test_suite(name):
    """Registers the unit_design analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _release_render_policy_test,
            _development_render_policy_test,
        ],
    )
