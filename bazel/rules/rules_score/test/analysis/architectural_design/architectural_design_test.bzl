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
"""TL2 tests of the architectural_design analysis contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "architectural_design")
load("//lib:analysis.bzl", "expect_failure_message")

_MAIN_SEQ = Label("//:fixtures/includes/dynamic/main_seq.puml")
_FOREIGN_FRAGMENT = Label("//fixtures/includes/other_pkg:frag.iuml")

# Same basename `foo.puml`; their directory-based stems both become `..._a_b__foo`.
_STEM_COLLISION = [
    "stem_collision/a/b/foo.puml",
    "stem_collision/a_b/foo.puml",
]

def _negative_test(name, impl, **kwargs):
    util.helper_target(architectural_design, name = name + "_design", **kwargs)
    analysis_test(name = name, impl = impl, target = ":" + name + "_design", expect_failure = True)

def _includes_foreign_package_impl(env, target):
    expect_failure_message(
        env,
        target,
        "{}: 'fixtures/includes/other_pkg/frag.iuml' lives outside package '{}'; ".format(
            target.label,
            target.label.package,
        ) +
        ".iuml fragments must live in the package of the target, or below it, " +
        "so their `!include` paths resolve when the docs are staged",
    )

def _includes_foreign_package_test(name):
    _negative_test(name, _includes_foreign_package_impl, dynamic = [_MAIN_SEQ, _FOREIGN_FRAGMENT])

def _includes_foreign_diagram_impl(env, target):
    expect_failure_message(
        env,
        target,
        "architectural_design {} view 'dynamic': 'fixtures/includes/dynamic/main_seq.puml' lives outside package '{}'; ".format(
            target.label,
            target.label.package,
        ) +
        "with `.iuml` fragments in the target, every diagram must live in the package of the target, " +
        "or below it, so `!include` paths resolve when the docs are staged",
    )

def _includes_foreign_diagram_test(name):
    _negative_test(name, _includes_foreign_diagram_impl, dynamic = [_MAIN_SEQ, "local.iuml"])

def _includes_generated_impl(env, target):
    fragment = "{}/{}.iuml".format(target.label.package, target.label.name[:-len("_design")] + "_generated")
    expect_failure_message(
        env,
        target,
        "{}: '{}' is generated; .iuml fragments must be source files, ".format(target.label, fragment) +
        "as the `!include` path of a diagram cannot name a generated file",
    )

def _includes_generated_test(name):
    util.helper_target(
        native.genrule,
        name = name + "_generated",
        outs = [name + "_generated.iuml"],
        cmd = "echo \"' generated\" > $@",
    )
    _negative_test(name, _includes_generated_impl, dynamic = [_MAIN_SEQ, ":" + name + "_generated.iuml"])

def _stem_collision_impl(env, target):
    expect_failure_message(
        env,
        target,
        "{label}: '{pkg}/stem_collision/a/b/foo.puml' and '{pkg}/stem_collision/a_b/foo.puml' ".format(
            label = target.label,
            pkg = target.label.package,
        ) +
        "both disambiguate to the output stem 'stem_collision_a_b__foo'; " +
        "rename one of these files so their stems differ",
    )

def _stem_collision_test(name):
    _negative_test(name, _stem_collision_impl, static = _STEM_COLLISION)

def architectural_design_test_suite(name):
    """Registers the architectural_design analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _includes_foreign_package_test,
            _includes_foreign_diagram_test,
            _includes_generated_test,
            _stem_collision_test,
        ],
    )
