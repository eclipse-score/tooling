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

load("//bazel/rules/rules_score/private:diagram_svgs.bzl", "SCORE_SVG_SUFFIX")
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
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_metadata")

_TESTS_FRAGMENT = "tests.rst.inc"

_KINDS = {"cc": "C++", "rust": "Rust"}

def _render_implementation(impl):
    """Returns the blocks of one implementation target."""
    blocks = [
        rst.directive("rubric", rst.label(impl.label)),
        [rst.badge(_KINDS[impl.kind], "primary")],
    ]
    for title, files in [("Sources", impl.sources), ("Headers", impl.headers)]:
        if files:
            blocks.append(rst.directive(
                "dropdown",
                "{} ({})".format(title, len(files)),
                content = rst.bullet_list([rst.literal(path) for path in files]),
            ))
    return blocks

def render_unit_page(label, fragments, impls, tests_fragment, maturity):
    """Returns the page of a unit.

    Args:
        label: Label of the unit.
        fragments: Paths of the design fragments, relative to the page.
        impls: Implementation targets, each `struct(label, kind, sources, headers)`: the kind is
            "cc" or "rust", sources and headers are the paths to list.
        tests_fragment: Path of the fragment listing the test cases, relative to the page, or
            None without tests.
        maturity: Maturity of the unit.

    Returns:
        Page content.
    """
    return rst.page(label.name, [
        [rst.label(label)],
        rst.section("Unit Design", [rst.include(fragment) for fragment in fragments]),
        rst.section("Implementation", [block for impl in impls for block in _render_implementation(impl)]),
        rst.section("Tests", [rst.include(tests_fragment)] if tests_fragment else []),
    ], maturity_metadata(maturity))

def _tests_fragment(ctx, tests_lobster):
    """Declares the fragment listing the test cases of `tests_lobster`."""
    fragment = ctx.actions.declare_file("{}_tests_page/{}".format(ctx.label.name, _TESTS_FRAGMENT))
    ctx.actions.run(
        inputs = [tests_lobster],
        outputs = [fragment],
        executable = ctx.executable._unit_tests_page,
        arguments = ["--lobster", tests_lobster.path, "--out", fragment.path],
        mnemonic = "UnitTestsPage",
        progress_message = "Listing the test cases of %s" % ctx.label.name,
    )
    return fragment

def _shown_file(file):
    """Returns the path of `file` as listed on the unit page: below the repository's root."""
    return file.short_path.removeprefix("../")

def unit_docs(ctx, design_files, design_svgs, impls, tests_lobster):
    """Declares the documentation subtree of a unit.

    Args:
        ctx: Rule context of the unit.
        design_files: Files of the unit designs.
        design_svgs: Dict from a diagram of `design_files` to its drawn SVG.
        impls: Implementation targets, each `struct(label, kind, sources, headers)` with the
            files of the target.
        tests_lobster: The gtest.lobster of the unit's tests, or None without tests.

    Returns:
        Result of `docs_tree()`.
    """
    doc_files = filter_doc_files(design_files)
    common_dir = find_common_directory(doc_files)
    assets = []
    fragments = {}
    named = {}
    for file in doc_files:
        path = compute_relative_path(file, common_dir)
        if is_document_file(file):
            # ".inc" keeps Sphinx from building the fragment as a page of its own.
            path += ".inc"
            fragments[path] = True
        else:
            named.setdefault(file.basename, []).append(file)
        assets.append((path, file))

    # Included fragments resolve .. uml:: and .. image:: paths against the unit page, so a
    # file with a unique name is also reachable by its name alone.
    assets.extend([(name, files[0]) for name, files in named.items() if len(files) == 1])

    # The SVG stands beside every name of its diagram.
    assets.extend([(path + SCORE_SVG_SUFFIX, design_svgs[file]) for path, file in assets if file in design_svgs])

    tests_fragment = None
    if tests_lobster:
        tests_fragment = _TESTS_FRAGMENT
        assets.append((tests_fragment, _tests_fragment(ctx, tests_lobster)))

    shown = [
        struct(
            label = impl.label,
            kind = impl.kind,
            sources = [_shown_file(file) for file in impl.sources],
            headers = [_shown_file(file) for file in impl.headers],
        )
        for impl in impls
    ]
    return docs_tree(
        ctx,
        "unit",
        pages = {"index.rst": render_unit_page(ctx.label, fragments.keys(), shown, tests_fragment, ctx.attr.maturity)},
        assets = assets_by_path(ctx.label, assets),
    )
