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

"""TL1 tests of the collection helpers in collect.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:collect.bzl", "merge_file_lists_by_name", "unique_by_label")

def _target(label, name):
    return struct(label = Label(label), name = name)

def collect_test_suite(name):
    """Defines loading-phase tests for collection and deduplication.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    unique = unique_by_label([
        _target("//pkg:first", "first"),
        _target("//pkg:second", "second"),
        _target("//pkg:first", "duplicate"),
    ])
    loadingtest.equals(env, "unique_by_label_first_occurrence", ["first", "second"], [target.name for target in unique])
    loadingtest.equals(env, "unique_by_label_empty", [], unique_by_label([]))

    dst = {"failuremodes.lobster": ["first.lobster", "shared.lobster"], "assessments.lobster": ["assessment.lobster"]}
    src = {"failuremodes.lobster": ["shared.lobster", "second.lobster"], "fta_root_causes.lobster": ["rootcause.lobster"]}
    loadingtest.equals(
        env,
        "merge_file_lists_by_name_order_and_dedup",
        {
            "failuremodes.lobster": ["first.lobster", "shared.lobster", "second.lobster"],
            "assessments.lobster": ["assessment.lobster"],
            "fta_root_causes.lobster": ["rootcause.lobster"],
        },
        merge_file_lists_by_name(dst, src),
    )
