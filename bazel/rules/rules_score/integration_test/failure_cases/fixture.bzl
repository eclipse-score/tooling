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

"""Provide shared rules_score targets for integration failure fixtures."""

load("@rules_cc//cc:defs.bzl", "cc_library", "cc_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "component",
    "dependable_element",
    "unit",
    "unit_design",
)

def fixture(
        maturity = "release",
        element_maturity = None,
        dep_integrity = None,
        lock = None,
        nested = False,
        aou_forwarding = None,
        static = "//base:static_design.puml",
        internal_api = [],
        design = "//base:class_design.puml",
        implementation_deps = [],
        requirements_suffix = "",
        test_src = "//base:my_unit_test.cpp"):
    """Instantiate a standard rules_score integration fixture.

    Args:
        maturity: Maturity level assigned to the fixture.
        element_maturity: Maturity of the dependable element; defaults to `maturity`.
        dep_integrity: If set, `my_element` depends on a second element `dep_element` of this integrity level.
        lock: Optional test-case coverage lock input.
        nested: Whether the unit, requirements and lock move into a `NestedComponent` below `SampleComponent`.
        aou_forwarding: Optional chain-forwarding YAML of the dependable element.
        static: Static architecture diagram label.
        internal_api: Internal API diagram labels.
        design: Unit design diagram label.
        implementation_deps: Dependencies supplied to the implementation.
        requirements_suffix: Suffix used when selecting requirement targets.
        test_src: Unit test source label.
    """
    architectural_design(
        name = "my_arch",
        maturity = maturity,
        static = [static],
        internal_api = internal_api,
    )

    unit_design(
        name = "my_unit_design",
        static = [design],
    )

    cc_library(
        name = "unit_hdr",
        hdrs = ["//base:my_unit.h"],
    )

    cc_library(
        name = "unit_lib",
        srcs = ["//base:my_unit.cpp"],
        deps = [":unit_hdr"] + implementation_deps,
    )

    cc_test(
        name = "unit_test",
        srcs = [test_src],
        deps = [
            ":unit_lib",
            "@googletest//:gtest_main",
        ],
    )

    unit(
        name = "MyUnit",
        implementation = [":unit_lib"],
        maturity = maturity,
        scope = [":unit_hdr"],
        tests = [":unit_test"],
        unit_design = [":my_unit_design"],
    )

    requirements = [
        "//base:component_requirements" + requirements_suffix,
        "//base:feature_requirements" + requirements_suffix,
        "//base:assumed_system_requirements" + requirements_suffix,
    ]
    if nested:
        component(
            name = "NestedComponent",
            components = [":MyUnit"],
            maturity = maturity,
            requirements = requirements,
            test_case_coverage_lock = lock,
            tests = [],
        )
        component(
            name = "SampleComponent",
            components = [":NestedComponent"],
            maturity = maturity,
            requirements = [],
            tests = [],
        )
    else:
        component(
            name = "SampleComponent",
            components = [":MyUnit"],
            maturity = maturity,
            requirements = requirements,
            test_case_coverage_lock = lock,
            tests = [],
        )

    deps = []
    if dep_integrity:
        dependable_element(
            name = "dep_element",
            architectural_design = [":my_arch"],
            components = [":SampleComponent"],
            dependability_analysis = [],
            integrity_level = dep_integrity,
            maturity = element_maturity or maturity,
            requirements = ["//base:feature_requirements" + requirements_suffix],
            tests = [],
        )
        deps = [":dep_element"]

    dependable_element(
        name = "my_element",
        aou_forwarding = aou_forwarding,
        architectural_design = [":my_arch"],
        components = [":SampleComponent"],
        dependability_analysis = [],
        deps = deps,
        integrity_level = "B",
        maturity = element_maturity or maturity,
        requirements = ["//base:feature_requirements" + requirements_suffix],
        tests = [],
    )
