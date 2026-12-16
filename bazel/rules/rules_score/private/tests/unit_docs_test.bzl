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

_UNIT_PAGE = """:score-maturity: release

unit\\_a
=======

``//pkg:unit_a``

Unit Design
-----------

.. include:: design.rst.inc

.. include:: notes.md.inc
   :parser: myst_parser.sphinx_

Implementation
--------------

.. rubric:: ``//pkg:lib``

:bdg-primary:`C++`

.. dropdown:: Sources (2)

   - ``pkg/lib.cc``
   - ``other+/gen.cc``

.. dropdown:: Headers (1)

   - ``pkg/lib.h``

.. rubric:: ``//pkg:crate``

:bdg-primary:`Rust`

.. dropdown:: Sources (1)

   - ``pkg/lib.rs``

Tests
-----

.. include:: tests.rst.inc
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
            [
                struct(
                    label = _label("lib"),
                    kind = "cc",
                    sources = ["pkg/lib.cc", "other+/gen.cc"],
                    headers = ["pkg/lib.h"],
                ),
                struct(label = _label("crate"), kind = "rust", sources = ["pkg/lib.rs"], headers = []),
            ],
            "tests.rst.inc",
            "release",
        ),
    )
    loadingtest.equals(
        env,
        "unit_page_without_content",
        ":score-maturity: development\n\nunit\\_a\n=======\n\n``//pkg:unit_a``\n",
        render_unit_page(_label("unit_a"), [], [], None, "development"),
    )
    loadingtest.equals(
        env,
        "unit_page_target_without_files",
        ":score-maturity: development\n\nunit\\_a\n=======\n\n``//pkg:unit_a``\n\nImplementation\n--------------\n\n.. rubric:: ``//pkg:lib``\n\n:bdg-primary:`C++`\n",
        render_unit_page(_label("unit_a"), [], [struct(label = _label("lib"), kind = "cc", sources = [], headers = [])], None, "development"),
    )
