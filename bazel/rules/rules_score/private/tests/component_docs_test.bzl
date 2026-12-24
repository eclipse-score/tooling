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

"""TL1 tests of the component page renderer."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:component_docs.bzl", "render_component_pages")

def _label(name):
    return struct(repo_name = "", package = "pkg", name = name)

_PAGE = "components/_main/pkg/comp/index"

_COMPONENT_PAGE = """:score-maturity: release

comp
====

``//pkg:comp``

.. toctree::
   :hidden:

   requirements
   subcomponents
   units

Requirements
------------

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`list-unordered` req
      :link: ../../../../component_requirements/_main/pkg/req/req
      :link-type: doc

   .. grid-item-card:: :octicon:`list-unordered` req\\_extra
      :link: ../../../../component_requirements/_main/pkg/req_extra/req_extra
      :link-type: doc

Subcomponents
-------------

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`package` nested
      :link: ../nested/index
      :link-type: doc

Units
-----

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`file-code` unit\\_a
      :link: ../../../../units/_main/pkg/unit_a/index
      :link-type: doc
"""

_REQUIREMENTS_PAGE = """Requirements
============

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`list-unordered` req
      :link: ../../../../component_requirements/_main/pkg/req/req
      :link-type: doc

   .. grid-item-card:: :octicon:`list-unordered` req\\_extra
      :link: ../../../../component_requirements/_main/pkg/req_extra/req_extra
      :link-type: doc

.. toctree::
   :hidden:

   req <../../../../component_requirements/_main/pkg/req/req>
   req_extra <../../../../component_requirements/_main/pkg/req_extra/req_extra>
"""

def component_docs_test_suite(name):
    """Defines loading-phase tests for the component pages.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    pages = render_component_pages(
        _label("comp"),
        ["component_requirements/_main/pkg/req/req", "component_requirements/_main/pkg/req_extra/req_extra"],
        ["components/_main/pkg/nested/index"],
        ["units/_main/pkg/unit_a/index"],
        False,
        _PAGE,
        "release",
    )
    loadingtest.equals(env, "component_page", _COMPONENT_PAGE, pages["index.rst"])
    loadingtest.equals(env, "component_group_pages", ["index.rst", "requirements.rst", "subcomponents.rst", "units.rst"], sorted(pages.keys()))
    loadingtest.equals(env, "component_requirements_page", _REQUIREMENTS_PAGE, pages["requirements.rst"])
    loadingtest.equals(
        env,
        "component_page_without_content",
        {"index.rst": ":score-maturity: development\n\ncomp\n====\n\n``//pkg:comp``\n"},
        render_component_pages(_label("comp"), [], [], [], False, _PAGE, "development"),
    )
    loadingtest.equals(
        env,
        "component_test_specification_page",
        ":score-maturity: development\n\ncomp\n====\n\n``//pkg:comp``\n\n.. toctree::\n   :hidden:\n\n   test_specifications\n\nTest Specifications\n-------------------\n\n.. grid:: 1 2 2 3\n   :gutter: 3\n\n   .. grid-item-card:: :octicon:`checklist` functional\n      :link: test_specifications/functional\n      :link-type: doc\n",
        render_component_pages(
            _label("comp"),
            [],
            [],
            [],
            False,
            _PAGE,
            "development",
            ["components/_main/pkg/comp/test_specifications/functional"],
        )["index.rst"],
    )
    loadingtest.equals(
        env,
        "component_page_with_coverage",
        ":score-maturity: development\n\ncomp\n====\n\n``//pkg:comp``\n\nTest Case Coverage\n------------------\n\n.. grid:: 1 2 2 3\n   :gutter: 3\n\n   .. grid-item-card:: :octicon:`checklist` Traceability report\n      :link: ../../../../traceability_report/test_case_coverage\n      :link-type: doc\n\n      Which test cases cover which component requirements.\n",
        render_component_pages(_label("comp"), [], [], [], True, _PAGE, "development")["index.rst"],
    )
