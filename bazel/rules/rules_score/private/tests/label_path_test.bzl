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

"""TL1 tests of the label helpers in label_path.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_display", "label_path", "lobster_label", "repo_relative_label", "repo_segment")

def label_path_test_suite(name):
    """Defines loading-phase tests for repo_segment, label_path, label_display, lobster_label and repo_relative_label.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    for case, repo_name, expected in [
        ("main_repo", "", "_main"),
        ("module_without_version", "mod+", "mod"),
        ("module_with_plus_version", "mod+1.2.3", "mod"),
        ("module_with_tilde_version", "mod~1.2.3", "mod"),
        ("extension_repo_keeps_canonical_name", "mod++ext+repo", "mod++ext+repo"),
    ]:
        loadingtest.equals(
            env,
            "repo_segment_" + case,
            expected,
            repo_segment(struct(repo_name = repo_name)),
        )

    for case, label, expected in [
        ("root_package", struct(repo_name = "", package = "", name = "lib"), "_main/lib"),
        ("nested_package", struct(repo_name = "mod+", package = "a/b", name = "lib"), "mod/a/b/lib"),
        ("name_with_slash", struct(repo_name = "", package = "a", name = "b/c"), "_main/a/b/c"),
    ]:
        loadingtest.equals(
            env,
            "label_path_" + case,
            expected,
            label_path(label),
        )

    for case, label, expected in [
        ("main_repo", struct(repo_name = "", package = "a/b", name = "lib"), "//a/b:lib"),
        ("root_package", struct(repo_name = "", package = "", name = "lib"), "//:lib"),
        ("module_repo", struct(repo_name = "mod+1.2.3", package = "a", name = "lib"), "@mod//a:lib"),
        ("extension_repo_keeps_canonical_name", struct(repo_name = "mod++ext+repo", package = "a", name = "lib"), "@mod++ext+repo//a:lib"),
    ]:
        loadingtest.equals(
            env,
            "label_display_" + case,
            expected,
            label_display(label),
        )

    for case, label, expected in [
        ("main_repo", struct(repo_name = "", package = "", name = "lib"), "//:lib"),
        ("module_repo_has_no_at", struct(repo_name = "mod+1.2.3", package = "", name = "lib"), "mod//:lib"),
    ]:
        loadingtest.equals(
            env,
            "lobster_label_" + case,
            expected,
            lobster_label(label),
        )

    for case, label, expected in [
        ("main_repo", struct(repo_name = "", package = "a/b", name = "lib"), "//a/b:lib"),
        ("module_repo_drops_repo", struct(repo_name = "mod+1.2.3", package = "a", name = "lib"), "//a:lib"),
    ]:
        loadingtest.equals(
            env,
            "repo_relative_label_" + case,
            expected,
            repo_relative_label(label),
        )
