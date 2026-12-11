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

"""TL1 tests of the RST syntax functions in docs_rst.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:docs_rst.bzl", "rst")

def docs_rst_test_suite(name):
    """Defines loading-phase tests for the functions of `rst`.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    loadingtest.equals(env, "text_plain", "a b", rst.text("a b"))
    loadingtest.equals(env, "text_markup_escaped", "a\\_b \\* \\` \\| \\\\", rst.text("a_b * ` | \\"))
    loadingtest.equals(env, "text_leading_dots_escaped", "\\.. note", rst.text(".. note"))

    loadingtest.equals(env, "literal", "``a_b``", rst.literal("a_b"))
    loadingtest.equals(env, "label", "``//pkg:lib_``", rst.label(struct(repo_name = "", package = "pkg", name = "lib_")))
    loadingtest.equals(env, "link", "`//pkg:a\\_b <x_y/index.html>`_", rst.link("//pkg:a_b", "x_y/index.html"))

    loadingtest.equals(env, "page", "T\n=\n\n- a\n\n- b\n", rst.page("T", [["- a"], [], ["- b"]]))
    loadingtest.equals(env, "page_title_escaped", "a\\_b\n====\n", rst.page("a_b", []))
    loadingtest.equals(env, "page_without_title", "- a\n", rst.page(None, [["- a"]]))
    loadingtest.equals(env, "page_metadata", ":k: v\n\nT\n=\n\n- a\n", rst.page("T", [["- a"]], [":k: v"]))

    loadingtest.equals(env, "section", ["S", "-", "", "a", "", "b"], rst.section("S", [["a"], ["b"]]))
    loadingtest.equals(env, "section_subsection", ["S", "~", "", "a"], rst.section("S", [["a"]], level = 2))
    loadingtest.equals(env, "section_fragment", ["S", "^", "", "a"], rst.section("S", [["a"]], level = 3))
    loadingtest.equals(env, "section_without_blocks", [], rst.section("S", []))
    loadingtest.equals(env, "section_with_empty_blocks", [], rst.section("S", [[], []]))

    loadingtest.equals(
        env,
        "toctree",
        [".. toctree::", "   :maxdepth: 1", "", "   a", "   b/c"],
        rst.toctree(["a", "b/c"]),
    )
    loadingtest.equals(
        env,
        "toctree_options",
        [".. toctree::", "   :maxdepth: 2", "   :caption: C", "", "   a"],
        rst.toctree(["a"], maxdepth = 2, caption = "C"),
    )
    loadingtest.equals(env, "toctree_without_maxdepth", [".. toctree::", "", "   a"], rst.toctree(["a"], maxdepth = None))
    loadingtest.equals(env, "toctree_empty", [], rst.toctree([]))

    loadingtest.equals(env, "include_rst", [".. include:: a.rst.inc"], rst.include("a.rst.inc"))
    for case, path in [("include_md", "a.md"), ("include_md_inc", "a.md.inc")]:
        loadingtest.equals(
            env,
            case,
            [".. include:: " + path, "   :parser: myst_parser.sphinx_"],
            rst.include(path),
        )

    loadingtest.equals(env, "uml", [".. uml:: d.puml"], rst.uml("d.puml"))

    loadingtest.equals(env, "bullet_list", ["- a", "- b"], rst.bullet_list(["a", "b"]))
    loadingtest.equals(env, "bullet_list_empty", [], rst.bullet_list([]))
    loadingtest.equals(env, "badge", ":bdg-secondary:`a\\_b`", rst.badge("a_b"))
    loadingtest.equals(env, "badge_style", ":bdg-info:`2 pages`", rst.badge("2 pages", "info"))

    loadingtest.equals(
        env,
        "only",
        [".. only:: tag", "", "   a", "", "   b"],
        rst.only("tag", [["a"], ["b"]]),
    )
    loadingtest.equals(env, "only_empty", [], rst.only("tag", [[]]))
