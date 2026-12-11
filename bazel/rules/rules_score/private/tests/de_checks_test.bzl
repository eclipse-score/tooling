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
"""TL1 tests of the structural checks in de_checks.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:de_checks.bzl", "integrity_violations", "maturity_violations", "structural_findings")

def de_checks_test_suite(name):
    """Defines loading-phase tests for the structural dependable-element checks.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)
    de = Label("//pkg:de")

    loadingtest.equals(
        env,
        "integrity_lower_dependency_is_reported",
        [
            "Integrity level violation: '@@//pkg:de' (level B) depends on '@@//dep:low' (level A). " +
            "A dependable element must not depend on elements with a lower integrity level.",
        ],
        integrity_violations(de, "B", [struct(label = Label("//dep:low"), integrity_level = "A")]),
    )

    loadingtest.equals(
        env,
        "integrity_equal_or_higher_dependency_is_accepted",
        [],
        integrity_violations(de, "B", [
            struct(label = Label("//dep:same"), integrity_level = "B"),
            struct(label = Label("//dep:high"), integrity_level = "D"),
        ]),
    )

    development_unit = struct(kind = "unit", label = Label("//units:unit"), maturity = "development")
    release_component = struct(kind = "component", label = Label("//comp:comp"), maturity = "release")

    loadingtest.equals(
        env,
        "maturity_development_subject_in_release_element_is_reported",
        ["Unit '@@//units:unit' has maturity = \"development\" inside release dependable element '@@//pkg:de'."],
        maturity_violations(de, "release", [development_unit, release_component]),
    )

    loadingtest.equals(
        env,
        "maturity_development_element_accepts_development_subjects",
        [],
        maturity_violations(de, "development", [development_unit]),
    )

    loadingtest.equals(
        env,
        "structural_findings_aggregates_scope_integrity_and_maturity",
        [
            "Unit @@//units:unit depends on @@//other:lib, but the dependency is not in any certified scope (package '//other' is not covered).",
            "Integrity level violation: '@@//pkg:de' (level B) depends on '@@//dep:low' (level A). " +
            "A dependable element must not depend on elements with a lower integrity level.",
            "Unit '@@//units:unit' has maturity = \"development\" inside release dependable element '@@//pkg:de'.",
        ],
        structural_findings(
            label = de,
            maturity = "release",
            integrity_level = "B",
            certified_scopes = [Label("//units:impl")],
            unit_dependency_closures = [struct(
                unit_label = Label("//units:unit"),
                dependencies = depset([Label("//units:impl"), Label("//other:lib")]),
            )],
            integrity_dependencies = [struct(label = Label("//dep:low"), integrity_level = "A")],
            maturity_subjects = [development_unit],
        ),
    )

    loadingtest.equals(
        env,
        "structural_findings_is_empty_without_findings",
        [],
        structural_findings(
            label = de,
            maturity = "release",
            integrity_level = "B",
            certified_scopes = [Label("//units:impl")],
            unit_dependency_closures = [struct(
                unit_label = Label("//units:unit"),
                dependencies = depset([Label("//units:impl")]),
            )],
            integrity_dependencies = [],
            maturity_subjects = [release_component],
        ),
    )
