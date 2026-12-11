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
"""Documentation subtree of a unit: its page, and its design files beside it."""

load("//bazel/rules/rules_score/private:docs_rst.bzl", "rst")
load(
    "//bazel/rules/rules_score/private:docs_tree.bzl",
    "assets_by_path",
    "compute_relative_path",
    "docs_tree",
    "filter_doc_files",
    "find_common_directory",
    "is_document_file",
)
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_stamp")

def render_unit_page(label, fragments, impls, test_labels, maturity):
    """Returns the page of a unit.

    Args:
        label: Label of the unit.
        fragments: Paths of the design fragments, relative to the page.
        impls: Labels of the implementation targets.
        test_labels: Labels of the tests; duplicates are listed once.
        maturity: Maturity of the unit.

    Returns:
        Page content.
    """

    # Dict keys are unique and keep their order.
    tests = {rst.label(test): True for test in test_labels}.keys()
    return rst.page(label.name, [
        [rst.label(label)],
        maturity_stamp(maturity),
        rst.section("Unit Design", [rst.include(fragment) for fragment in fragments]),
        rst.section("Implementation", [rst.bullet_list([rst.label(impl) for impl in impls])]),
        rst.section("Tests", [rst.bullet_list(tests)]),
    ])

def unit_docs(ctx, design_files, impls, test_labels):
    """Declares the documentation subtree of a unit.

    Args:
        ctx: Rule context of the unit.
        design_files: Files of the unit designs.
        impls: Labels of the implementation targets.
        test_labels: Labels of the tests.

    Returns:
        Result of `docs_tree()`.
    """
    doc_files = filter_doc_files(design_files)
    common_dir = find_common_directory(doc_files)
    assets = []
    fragments = {}
    for file in doc_files:
        if is_document_file(file):
            # ".inc" keeps Sphinx from building the fragment as a page of its own.
            path = compute_relative_path(file, common_dir) + ".inc"
            fragments[path] = True
        else:
            # Included fragments resolve .. uml:: and .. image:: paths against
            # the unit page, so assets lie beside it.
            path = file.basename
        assets.append((path, file))
    return docs_tree(
        ctx,
        "unit",
        pages = {"index.rst": render_unit_page(ctx.label, fragments.keys(), impls, test_labels, ctx.attr.maturity)},
        assets = assets_by_path(ctx.label, assets),
    )
