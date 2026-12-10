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

"""TL1 tests of the pure helpers in de_doc_staging.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load(
    "//bazel/rules/rules_score/private:de_doc_staging.bzl",
    "architectural_design_root",
    "check_staged_path",
    "compute_relative_path",
    "filter_doc_files",
    "find_common_directory",
    "is_document_file",
    "new_staging",
)

def _file(short_path):
    basename = short_path.rpartition("/")[2]
    return struct(
        short_path = short_path,
        basename = basename,
        extension = basename.rpartition(".")[2] if "." in basename else "",
    )

def de_doc_staging_test_suite(name):
    """Defines loading-phase tests for the staging path helpers.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    loadingtest.equals(env, "common_dir_empty", "", find_common_directory([]))
    loadingtest.equals(env, "common_dir_single", "pkg/docs", find_common_directory([_file("pkg/docs/a.rst")]))
    loadingtest.equals(
        env,
        "common_dir_shared_prefix",
        "pkg/docs",
        find_common_directory([_file("pkg/docs/a.rst"), _file("pkg/docs/sub/b.rst")]),
    )
    loadingtest.equals(
        env,
        "common_dir_diverging",
        "pkg",
        find_common_directory([_file("pkg/docs/a.rst"), _file("pkg/other/b.rst")]),
    )
    loadingtest.equals(
        env,
        "common_dir_disjoint",
        "",
        find_common_directory([_file("a/x.rst"), _file("b/y.rst")]),
    )

    loadingtest.equals(env, "relative_no_common", "a.rst", compute_relative_path(_file("pkg/a.rst"), ""))
    loadingtest.equals(env, "relative_same_dir", "a.rst", compute_relative_path(_file("pkg/docs/a.rst"), "pkg/docs"))
    loadingtest.equals(
        env,
        "relative_nested",
        "sub/deep/a.rst",
        compute_relative_path(_file("pkg/docs/sub/deep/a.rst"), "pkg/docs"),
    )
    loadingtest.equals(
        env,
        "relative_sibling_prefix_is_not_nested",
        "a.rst",
        compute_relative_path(_file("pkg/docs2/a.rst"), "pkg/docs"),
    )

    loadingtest.equals(
        env,
        "filter_doc_files_keeps_docs",
        ["a.rst", "b.png", "c.puml"],
        [f.basename for f in filter_doc_files([_file("a.rst"), _file("b.png"), _file("c.puml"), _file("d.cc"), _file("e")])],
    )
    loadingtest.equals(env, "document_rst", True, is_document_file(_file("a.rst")))
    loadingtest.equals(env, "document_md", True, is_document_file(_file("a.md")))
    loadingtest.equals(env, "document_png", False, is_document_file(_file("a.png")))

    loadingtest.equals(
        env,
        "design_root_truncates_at_target",
        "pkg/my_arch",
        architectural_design_root(
            [_file("pkg/my_arch/static/index.rst"), _file("pkg/my_arch/static/diagram.puml")],
            "my_arch",
        ),
    )
    loadingtest.equals(
        env,
        "design_root_without_target_segment",
        "pkg/static",
        architectural_design_root([_file("pkg/static/index.rst")], "my_arch"),
    )

    staging = new_staging()
    loadingtest.equals(env, "check_first_claim", False, check_staged_path(staging, "sec/a.rst", "//pkg:one"))
    loadingtest.equals(env, "check_cross_label_collision", True, check_staged_path(staging, "sec/a.rst", "//pkg:two"))
    loadingtest.equals(env, "check_same_label_collision", True, check_staged_path(staging, "sec/a.rst", "//pkg:one"))
    loadingtest.equals(
        env,
        "check_collision_messages",
        [
            "'sec/a.rst' would be staged by both //pkg:one and //pkg:two; rename one of the conflicting files",
            "'sec/a.rst' would be staged twice from //pkg:one; two of its files resolve to the same relative path -- rename one",
        ],
        staging.errors,
    )
