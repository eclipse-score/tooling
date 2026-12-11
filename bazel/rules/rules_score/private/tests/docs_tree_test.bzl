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

"""TL1 tests of the pure helpers in docs_tree.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load(
    "//bazel/rules/rules_score/private:docs_tree.bzl",
    "assets_by_path",
    "compute_relative_path",
    "document_entries",
    "fileset_dests",
    "filesets_below_common_directory",
    "filter_doc_files",
    "find_common_directory",
    "is_document_file",
    "page_of",
    "plan_staging",
)

def _file(short_path, owner = "//pkg:one"):
    basename = short_path.rpartition("/")[2]
    return struct(
        short_path = short_path,
        basename = basename,
        extension = basename.rpartition(".")[2] if "." in basename else "",
        owner = owner,
    )

def _fileset(prefix, strip_prefix, files):
    return struct(files = tuple(files), prefix = prefix, strip_prefix = strip_prefix)

def docs_tree_test_suite(name):
    """Defines loading-phase tests for the doc staging helpers.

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
        ["a.rst", "b.png", "c.puml", "e.json"],
        [
            f.basename
            for f in filter_doc_files([_file("a.rst"), _file("b.png"), _file("c.puml"), _file("d.cc"), _file("e.json"), _file("f")])
        ],
    )
    loadingtest.equals(env, "document_rst", True, is_document_file(_file("a.rst")))
    loadingtest.equals(env, "document_md", True, is_document_file(_file("a.md")))
    loadingtest.equals(env, "document_png", False, is_document_file(_file("a.png")))
    loadingtest.equals(env, "page_of_rst", "a/b", page_of("a/b.rst"))
    loadingtest.equals(env, "page_of_md", "a/b", page_of("a/b.md"))
    loadingtest.equals(env, "page_of_fragment", "a/b.rst.inc", page_of("a/b.rst.inc"))

    loadingtest.equals(
        env,
        "document_entries",
        ["glossary/_main/pkg/x/a", "glossary/_main/pkg/x/sub/b"],
        document_entries("glossary", Label("@@//pkg:x"), ["a.rst", "c.png", "sub/b.md"]),
    )

    nested = [_file("pkg/design/a.rst"), _file("pkg/design/sub/b.puml")]
    disjoint = [_file("pkg/a.rst"), _file("../repo+/pkg/b.puml")]
    for case, files, paths in [
        ("filesets_below_common_directory", nested, ["a.rst", "sub/b.puml"]),
        ("filesets_without_common_directory", disjoint, ["a.rst", "b.puml"]),
    ]:
        loadingtest.equals(
            env,
            case,
            ["unit_designs/_main/pkg/x/" + path for path in paths],
            [
                dest
                for fileset in filesets_below_common_directory("unit_design", Label("@@//pkg:x"), files)
                for dest, _ in fileset_dests(fileset)
            ],
        )

    one = _file("a/x.rst")
    loadingtest.equals(
        env,
        "assets_same_file_twice",
        {"x.rst": one},
        assets_by_path("//pkg:one", [("x.rst", one), ("x.rst", one)]),
    )

    page = _file("pkg/x_docs/sub/a.rst")
    external = _file("../repo+/pkg/x_docs/b.puml")
    loadingtest.equals(
        env,
        "fileset_dests",
        [("units/x/sub/a.rst", page)],
        fileset_dests(_fileset("units/x/", "pkg/x_docs/", [page])),
    )
    loadingtest.equals(
        env,
        "fileset_dests_external_repo",
        [("units/x/b.puml", external)],
        fileset_dests(_fileset("units/x/", "../repo+/pkg/x_docs/", [external])),
    )

    first = _file("one/a.rst")
    second = _file("two/a.rst", owner = "//pkg:two")
    shared = plan_staging([_fileset("s/", "one/", [first]), _fileset("s/", "one/", [first])])
    loadingtest.equals(env, "plan_same_file_twice", ({"s/a.rst": first}, []), (shared.files, shared.errors))

    loadingtest.equals(
        env,
        "plan_two_labels_one_path",
        ["'s/a.rst' would be staged by both //pkg:one and //pkg:two; rename one of the conflicting files"],
        plan_staging([_fileset("s/", "one/", [first]), _fileset("s/", "two/", [second])]).errors,
    )

    third = _file("three/a.rst")
    loadingtest.equals(
        env,
        "plan_one_label_one_path",
        ["'s/a.rst' would be staged twice from //pkg:one; two of its files resolve to the same relative path -- rename one"],
        plan_staging([_fileset("s/", "one/", [first]), _fileset("s/", "three/", [third])]).errors,
    )

    markdown = _file("two/a.md", owner = "//pkg:two")
    loadingtest.equals(
        env,
        "plan_rst_and_md_of_one_page",
        ["'s/a.rst' (//pkg:one) and 's/a.md' (//pkg:two) are the same page; rename one of the conflicting files"],
        plan_staging([_fileset("s/", "one/", [first]), _fileset("s/", "two/", [markdown])]).errors,
    )

    fragments = [_file("one/a.rst.inc"), _file("one/a.md.inc")]
    loadingtest.equals(env, "plan_fragments_are_no_pages", [], plan_staging([_fileset("s/", "one/", fragments)]).errors)
