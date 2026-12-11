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

"""TL1 tests of the unit page renderer."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:unit_docs.bzl", "render_unit_page")

def _label(name):
    return struct(repo_name = "", package = "pkg", name = name)

_UNIT_PAGE = """unit\\_a
=======

``//pkg:unit_a``

.. rst-class:: score-stamp score-stamp-release

Maturity: **release**

Unit Design
-----------

.. include:: design.rst.inc

.. include:: notes.md.inc
   :parser: myst_parser.sphinx_

Implementation
--------------

- ``//pkg:lib``

Tests
-----

- ``//pkg:test_b``
- ``//pkg:test_a``
"""

def unit_docs_test_suite(name):
    """Defines loading-phase tests for the unit page.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    loadingtest.equals(
        env,
        "unit_page",
        _UNIT_PAGE,
        render_unit_page(
            _label("unit_a"),
            ["design.rst.inc", "notes.md.inc"],
            [_label("lib")],
            [_label("test_b"), _label("test_a"), _label("test_b")],
            "release",
        ),
    )
    loadingtest.equals(
        env,
        "unit_page_without_content",
        "unit\\_a\n=======\n\n``//pkg:unit_a``\n\n.. rst-class:: score-stamp score-stamp-development\n\nMaturity: **development**\n",
        render_unit_page(_label("unit_a"), [], [], [], "development"),
    )
