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
"""Minimal rules_score fixtures for TL2 analysis tests (the shared `fixtures/` files also serve TL3).

All fixtures are `manual` helper targets created with `util.helper_target`, so
they are only analysed through the test that uses them. They deliberately are
not release-conformant beyond what the tested contract needs.
"""

load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "assumed_system_requirements",
    "component",
    "component_requirements",
    "dependable_element",
    "feature_requirements",
    "unit",
    "unit_design",
)

_ASR_SRC = Label("//lib:fixtures/asr.trlc")
_COMP_REQ_SRC = Label("//lib:fixtures/comp_req_direct_asr.trlc")
_FEAT_SRC = Label("//lib:fixtures/feat.trlc")
_COVERAGE_LOCK = Label("//lib:fixtures/test_case_coverage.lock.yaml")
_DESIGN_SRC = Label("//lib:fixtures/design.puml")

def fixture_architectural_design(name, maturity = "release"):
    """architectural_design with a single static component diagram."""
    util.helper_target(
        architectural_design,
        name = name,
        static = [_DESIGN_SRC],
        maturity = maturity,
    )
    return ":" + name

def fixture_asr(name):
    """Minimal assumed_system_requirements with a single TRLC file."""
    util.helper_target(
        assumed_system_requirements,
        name = name,
        srcs = [_ASR_SRC],
    )
    return ":" + name

def fixture_feature_requirements(name, deps = []):
    """feature_requirements deriving from the fixture ASR; `deps` are assumed_system_requirements labels."""
    util.helper_target(
        feature_requirements,
        name = name,
        srcs = [_FEAT_SRC],
        deps = deps,
    )
    return ":" + name

def fixture_component_requirements(name, deps = []):
    """component_requirements deriving directly from the fixture ASR; `deps` are labels of requirements targets."""
    util.helper_target(
        component_requirements,
        name = name,
        srcs = [_COMP_REQ_SRC],
        deps = deps,
    )
    return ":" + name

def fixture_unit(name, maturity = "release", design_maturity = "release"):
    """Empty unit with an empty unit_design."""
    util.helper_target(unit_design, name = name + "_design", maturity = design_maturity)
    util.helper_target(
        unit,
        name = name,
        unit_design = [":" + name + "_design"],
        implementation = [],
        tests = [],
        maturity = maturity,
    )
    return ":" + name

def fixture_component(name, components = [], requirements = [], with_coverage_lock = False, tests = [], test_specs = [], maturity = "release"):
    """Component of `components`, `requirements`, `tests` and `test_specs`, optionally with a test case coverage lock."""
    util.helper_target(
        component,
        name = name,
        components = components,
        requirements = requirements,
        tests = tests,
        test_specs = test_specs,
        maturity = maturity,
        test_case_coverage_lock = _COVERAGE_LOCK if with_coverage_lock else None,
    )
    return ":" + name

def fixture_dependable_element(
        name,
        maturity = "release",
        integrity_level = "B",
        components = [],
        requirements = [],
        designs = [],
        deps = [],
        **kwargs):
    """Dependable element; `designs` are architectural_design labels, other inputs are empty.

    Returns the label of the `<name>_index` target, which owns the actions.
    """
    util.helper_target(
        dependable_element,
        name = name,
        architectural_design = designs,
        dependability_analysis = [],
        components = components,
        requirements = requirements,
        tests = [],
        deps = deps,
        integrity_level = integrity_level,
        maturity = maturity,
        **kwargs
    )
    return ":" + name + "_index"
