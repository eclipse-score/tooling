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

"""TL1 tests of the path functions in docs_layout.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "doc_dir", "doc_path", "relpath")

def _label(name, package = "pkg", repo_name = ""):
    return struct(repo_name = repo_name, package = package, name = name)

def docs_layout_test_suite(name):
    """Defines loading-phase tests for doc_dir, doc_path and relpath.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    for kind, expected in [
        ("unit", "units/_main/pkg/x"),
        ("component", "components/_main/pkg/x"),
        ("feature_requirements", "feature_requirements/_main/pkg/x"),
        ("dependability_analysis", "dependability_analysis/_main/pkg/x"),
        ("safety_analysis", "dependability_analysis/_main/pkg/x"),
    ]:
        loadingtest.equals(env, "doc_dir_" + kind, expected, doc_dir(kind, _label("x")))

    loadingtest.equals(env, "doc_dir_external_repo", "units/mod/pkg/x", doc_dir("unit", _label("x", repo_name = "mod+1.0")))
    loadingtest.equals(env, "doc_path_index", "units/_main/pkg/x/index", doc_path("unit", _label("x")))
    loadingtest.equals(env, "doc_path_page", "glossary/_main/pkg/x/terms", doc_path("glossary", _label("x"), "terms"))

    for case, from_doc, to_doc, expected in [
        ("unrelated_kinds", "components/_main/pkg/comp/index", "units/_main/pkg/unit_a/index", "../../../../units/_main/pkg/unit_a/index"),
        ("sibling_directories", "components/_main/pkg/a/index", "components/_main/pkg/b/index", "../b/index"),
        ("same_directory", "a/b/index", "a/b/page", "page"),
        ("child", "a/index", "a/b/index", "b/index"),
        ("parent", "a/b/index", "a/index", "../index"),
        ("from_root", "index", "units/x/index", "units/x/index"),
    ]:
        loadingtest.equals(env, "relpath_" + case, expected, relpath(from_doc, to_doc))
