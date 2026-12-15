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
"""
Loading-phase unit tests for lobster_level() and unique_test_reports()
(bazel/rules/rules_score/private/lobster_config.bzl).

Both functions are pure Starlark -- they only read plain fields off their
inputs -- so `struct(path = ...)` fakes stand in for real File objects, and
skylib's `loadingtest` (not `analysistest`) is used: no target_under_test /
analysis phase is needed to exercise them.
"""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load(
    "//bazel/rules/rules_score/private:lobster_config.bzl",
    "lobster_level",
    "unique_test_reports",
)

def _fake_file(path):
    return struct(path = path)

def _policy(level):
    return level.policy if level else None

def lobster_config_test_suite(name):
    """Defines the loading-phase test suite for lobster_config.bzl helpers.

    Args:
        name: Suite name; individual test targets and the aggregating
            `<name>_tests` test_suite are derived from it.
    """
    env = loadingtest.make(name)

    # --- lobster_level: empty level is omitted by default ----------------------
    # An empty level that traces to another one would make LOBSTER flag every
    # item at the target level as missing a reference.

    loadingtest.equals(
        env,
        "level_empty_omitted",
        None,
        _policy(lobster_level("requirements", "Feature Requirements", [])),
    )

    loadingtest.equals(
        env,
        "level_empty_omitted_even_with_trace_to",
        None,
        _policy(lobster_level("requirements", "Component Requirements", [], trace_to = ["Feature Requirements"])),
    )

    # --- lobster_level: emit_empty keeps the trace-to edge active --------------
    # Used in release mode to force a checking level (e.g. Unit Test) to exist
    # without sources, so LOBSTER still reports the missing coverage.

    loadingtest.equals(
        env,
        "level_empty_emit_empty_keeps_trace_to",
        {"name": "Unit Test", "kind": "activity", "trace-to": ["Component Requirements"]},
        _policy(lobster_level("activity", "Unit Test", [], trace_to = ["Component Requirements"], emit_empty = True)),
    )

    loadingtest.equals(
        env,
        "level_empty_emit_empty_no_trace_to",
        {"name": "Public API", "kind": "implementation"},
        _policy(lobster_level("implementation", "Public API", [], emit_empty = True)),
    )

    # --- lobster_level: sources and trace-to -----------------------------------

    loadingtest.equals(
        env,
        "level_with_multiple_sources",
        {"name": "Feature Requirements", "kind": "requirements", "source": ["a.lobster", "b.lobster"]},
        _policy(lobster_level("requirements", "Feature Requirements", [_fake_file("a.lobster"), _fake_file("b.lobster")])),
    )

    loadingtest.equals(
        env,
        "level_with_multiple_trace_to",
        {
            "name": "Root Causes",
            "kind": "activity",
            "source": ["rc.lobster"],
            "trace-to": ["Failure Modes", "Public API"],
        },
        _policy(lobster_level("activity", "Root Causes", [_fake_file("rc.lobster")], trace_to = ["Failure Modes", "Public API"])),
    )

    # --- lobster_level: requires (OR-of-sources override) ----------------------
    # By default every level tracing to a target must cover each of its items.
    # `requires` relaxes this to "any one of a group is sufficient".

    loadingtest.equals(
        env,
        "level_with_requires_or_group",
        {
            "name": "Received AoUs",
            "kind": "requirements",
            "source": ["aou.lobster"],
            "requires": [["Component Requirements", "Forwarded AoUs"]],
        },
        _policy(lobster_level(
            "requirements",
            "Received AoUs",
            [_fake_file("aou.lobster")],
            requires = [["Component Requirements", "Forwarded AoUs"]],
        )),
    )

    loadingtest.equals(
        env,
        "level_with_requires_empty_group_omitted",
        {"name": "Received AoUs", "kind": "requirements", "source": ["aou.lobster"]},
        _policy(lobster_level("requirements", "Received AoUs", [_fake_file("aou.lobster")], requires = [[]])),
    )

    # --- lobster_level: the files are report inputs ----------------------------

    files = [_fake_file("a.lobster"), _fake_file("b.lobster")]
    loadingtest.equals(
        env,
        "level_files_are_report_inputs",
        files,
        lobster_level("requirements", "Feature Requirements", files).files,
    )

    # --- unique_test_reports -----------------------------------------------------

    loadingtest.equals(env, "reports_empty", [], unique_test_reports([]))

    unit_a_report = _fake_file("unit_a/test.xml")
    unit_b_report = _fake_file("unit_b/test.xml")
    loadingtest.equals(
        env,
        "reports_one_per_test_target",
        [unit_a_report, unit_b_report],
        unique_test_reports([
            depset([struct(test_label = "//a:test", xml = unit_a_report)]),
            depset([struct(test_label = "//b:test", xml = unit_b_report)]),
        ]),
    )

    # Distinct report files, so the depset cannot merge the two entries.
    unit_a_other_report = _fake_file("unit_a_other/test.xml")
    loadingtest.equals(
        env,
        "reports_shared_test_target_listed_once",
        [unit_a_report],
        unique_test_reports([
            depset([struct(test_label = "//a:test", xml = unit_a_report)]),
            depset([struct(test_label = "//a:test", xml = unit_a_other_report)]),
        ]),
    )
