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
"""TL2 tests of the assumptions_of_use analysis contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "assumptions_of_use")
load("//lib:analysis.bzl", "expect_failure_message")

_AOU_SRC = Label("//:fixtures/aou_root_cause/aou.trlc")

def _aou_in_aou_deps_impl(env, target):
    dep = target.label.same_package_label(target.label.name[:-len("_aous")] + "_dep_aous")
    expect_failure_message(
        env,
        target,
        "{}: deps must not hold the assumptions_of_use target {}; its AoUs would be extracted as own AoUs".format(
            target.label,
            dep,
        ),
    )

def _aou_in_aou_deps_test(name):
    util.helper_target(assumptions_of_use, name = name + "_dep_aous", srcs = [_AOU_SRC])
    util.helper_target(
        assumptions_of_use,
        name = name + "_aous",
        srcs = [_AOU_SRC],
        deps = [":" + name + "_dep_aous"],
    )
    analysis_test(
        name = name,
        impl = _aou_in_aou_deps_impl,
        target = ":" + name + "_aous",
        expect_failure = True,
    )

def assumptions_of_use_test_suite(name):
    """Registers the assumptions_of_use analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _aou_in_aou_deps_test,
        ],
    )
