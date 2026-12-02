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

"""TL2 tests of the rst_to_trlc action contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "rst_to_trlc")

_CROSS_PACKAGE_RST = Label("//fixtures/rst_cross_package:req.rst")

def _converter_action(env, target):
    return env.expect.that_target(target).action_named("RstToTrlc")

def _package_forwarded_impl(env, target):
    _converter_action(env, target).contains_at_least_args(["--package", "CustomPackage"])

def _package_forwarded_test(name):
    util.helper_target(
        rst_to_trlc,
        name = name + "_subject",
        srcs = ["aou.rst"],
        package = "CustomPackage",
    )
    analysis_test(name = name, impl = _package_forwarded_impl, target = name + "_subject")

def _ref_package_forwarded_impl(env, target):
    action = _converter_action(env, target)
    action.contains_at_least_args(["--ref-package", "FeatureRequirements"])
    env.expect.that_collection(action.actual.argv).contains_none_of(["--package"])

def _ref_package_forwarded_test(name):
    util.helper_target(
        rst_to_trlc,
        name = name + "_subject",
        srcs = ["aou.rst"],
        ref_package = "FeatureRequirements",
    )
    analysis_test(name = name, impl = _ref_package_forwarded_impl, target = name + "_subject")

def _default_packages_not_forwarded_impl(env, target):
    # ActionSubject.argv() formats values as templates, which breaks contains_none_of.
    argv = _converter_action(env, target).actual.argv
    env.expect.that_collection(argv).contains_none_of(["--package", "--ref-package"])

def _default_packages_not_forwarded_test(name):
    util.helper_target(
        rst_to_trlc,
        name = name + "_subject",
        srcs = ["aou.rst"],
    )
    analysis_test(name = name, impl = _default_packages_not_forwarded_impl, target = name + "_subject")

def _rst_inputs(action):
    return [f for f in action.inputs.to_list() if f.extension == "rst"]

def _outputs(target):
    return [f.short_path for f in target[DefaultInfo].files.to_list()]

def _argv_impl(env, target):
    action = _converter_action(env, target).actual
    src = _rst_inputs(action)
    out = action.outputs.to_list()
    env.expect.that_collection([f.short_path for f in src]).contains_exactly([target.label.package + "/aou.rst"])
    env.expect.that_collection(_outputs(target)).contains_exactly(
        ["{}/{}/0/aou.trlc".format(target.label.package, target.label.name)],
    )
    if len(src) != 1 or len(out) != 1:
        return
    env.expect.that_collection(action.argv[1:]).contains_exactly(
        [src[0].path, "--output", out[0].path, "--log-level", "warn"],
    ).in_order()

def _argv_test(name):
    util.helper_target(
        rst_to_trlc,
        name = name + "_subject",
        srcs = ["aou.rst"],
    )
    analysis_test(name = name, impl = _argv_impl, target = name + "_subject")

def _no_collision_impl(env, target):
    prefix = "{}/{}/".format(target.label.package, target.label.name)
    env.expect.that_collection(_outputs(target)).contains_exactly([prefix + "0/req.trlc", prefix + "1/req.trlc"])
    env.expect.that_collection([
        [f.short_path for f in _rst_inputs(a)]
        for a in target.actions
        if a.mnemonic == "RstToTrlc"
    ]).contains_exactly([
        [target.label.package + "/collision/a/req.rst"],
        [target.label.package + "/collision/b/req.rst"],
    ])

def _no_collision_test(name):
    util.helper_target(
        rst_to_trlc,
        name = name + "_subject",
        srcs = ["collision/a/req.rst", "collision/b/req.rst"],
    )
    analysis_test(name = name, impl = _no_collision_impl, target = name + "_subject")

def _cross_package_impl(env, target):
    env.expect.that_collection(_outputs(target)).contains_exactly(
        ["{}/{}/0/req.trlc".format(target.label.package, target.label.name)],
    )
    env.expect.that_collection([f.owner for f in target[DefaultInfo].files.to_list()]).contains_exactly([target.label])
    env.expect.that_collection(
        [f.short_path for f in _rst_inputs(_converter_action(env, target).actual)],
    ).contains_exactly([_CROSS_PACKAGE_RST.package + "/" + _CROSS_PACKAGE_RST.name])

def _cross_package_test(name):
    util.helper_target(
        rst_to_trlc,
        name = name + "_subject",
        srcs = [_CROSS_PACKAGE_RST],
    )
    analysis_test(name = name, impl = _cross_package_impl, target = name + "_subject")

def rst_to_trlc_test_suite(name):
    """Registers the rst_to_trlc analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _package_forwarded_test,
            _ref_package_forwarded_test,
            _default_packages_not_forwarded_test,
            _argv_test,
            _no_collision_test,
            _cross_package_test,
        ],
    )
