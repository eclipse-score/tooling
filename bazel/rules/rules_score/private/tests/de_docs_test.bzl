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

"""TL1 tests of the page renderers in de_docs.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load(
    "//bazel/rules/rules_score/private:de_docs.bzl",
    "render_assumed_system",
    "render_index",
    "render_section_page",
    "render_software_arch",
)
load("//bazel/rules/rules_score/private:docs_rst.bzl", "rst")

def _staged(feature_requirements = [], static = [], dynamic = [], other = [], analysis = []):
    return struct(
        feature_requirements = feature_requirements,
        architecture_by_view = {"static": static, "dynamic": dynamic, "public_api": [], "internal_api": []},
        architecture_other = other,
        dependability_analysis = analysis,
        design_names = {entry: entry.split("/")[0] for entry in static + dynamic},
    )

_SOFTWARE_ARCH_PAGE = """Software Architectural Level
============================

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`list-unordered` Feature Requirements
      :link: feat
      :link-type: doc

      What the element shall do.

   .. grid-item-card:: :octicon:`package` Static Design
      :link: software_arch_static
      :link-type: doc

      Components and how they relate.

   .. grid-item-card:: :octicon:`shield-check` Dependability Analysis
      :link: dfa
      :link-type: doc

      Failure modes and their root causes.

.. toctree::
   :hidden:

   Feature Requirements <feat>
   Static Design <software_arch_static>
   Dependability Analysis <dfa>
"""

# Several pages of one view are told apart by the names of their targets.
_STATIC_GROUP_PAGE = """Static Design
=============

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: a
      :link: a/static/index
      :link-type: doc

   .. grid-item-card:: b
      :link: b/static/index
      :link-type: doc

.. toctree::
   :hidden:

   a <a/static/index>
   b <b/static/index>
"""

_ASSUMED_SYSTEM_PAGE = """Assumed System
==============

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`alert` Assumptions of Use: one
      :link: x/one
      :link-type: doc

      Conditions the integrator has to fulfil.

   .. grid-item-card:: :octicon:`alert` Assumptions of Use: two
      :link: x/two
      :link-type: doc

      Conditions the integrator has to fulfil.

.. toctree::
   :hidden:

   Assumptions of Use: one <x/one>
   Assumptions of Use: two <x/two>
"""

_SECTIONS = [("components", "components"), ("traceability", "traceability_report/index")]

_INDEX_PAGE = """:score-maturity: release

Dependable element: my\\_de
==========================

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`package` Components
      :link: components
      :link-type: doc

      Requirements, design and tests of each component.

   .. grid-item-card:: :octicon:`git-branch` Traceability
      :link: traceability_report/index
      :link-type: doc

      LOBSTER report from requirements to tests.

.. toctree::
   :hidden:

   components
   Traceability <traceability_report/index>
"""

_INDEX_PAGE_OF_DEVELOPMENT_ELEMENT = """:score-maturity: development

Dependable element: my\\_de
==========================

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`package` Components
      :link: components
      :link-type: doc

      Requirements, design and tests of each component.

.. toctree::
   :hidden:

   components
"""

_SUBMODULES = """
.. only:: score_standalone

   Submodules
   ----------

   .. grid:: 1 2 2 3
      :gutter: 3

      .. grid-item-card:: :octicon:`package` a
         :link: a/index.html
         :link-type: url

         ``//a``
"""

def de_docs_test_suite(name):
    """Defines loading-phase tests for the render functions of the dependable element pages.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    loadingtest.equals(
        env,
        "section_page",
        "Glossary\n========\n\n.. toctree::\n   :maxdepth: 2\n\n   a\n   b\n",
        render_section_page("Glossary", ["a", "b"], maxdepth = 2),
    )

    pages = render_software_arch(_staged(
        feature_requirements = ["feat"],
        static = ["a/static/index", "b/static/index"],
        analysis = ["dfa"],
    ))
    loadingtest.equals(env, "software_arch_pages", ["software_arch", "software_arch_static"], sorted(pages.keys()))
    loadingtest.equals(env, "software_arch", _SOFTWARE_ARCH_PAGE, pages["software_arch"])
    loadingtest.equals(env, "software_arch_group", _STATIC_GROUP_PAGE, pages["software_arch_static"])
    loadingtest.equals(env, "software_arch_empty", {}, render_software_arch(_staged()))

    loadingtest.equals(
        env,
        "assumed_system",
        _ASSUMED_SYSTEM_PAGE,
        render_assumed_system(struct(assumed_system_requirements = [], assumptions_of_use = ["x/one", "x/two"])),
    )
    loadingtest.equals(env, "assumed_system_empty", None, render_assumed_system(struct(assumed_system_requirements = [], assumptions_of_use = [])))

    loadingtest.equals(
        env,
        "index",
        _INDEX_PAGE,
        render_index("my_de", _SECTIONS, [], "release"),
    )
    loadingtest.equals(
        env,
        "index_of_development_element",
        _INDEX_PAGE_OF_DEVELOPMENT_ELEMENT,
        render_index(
            "my_de",
            [("components", "components")],
            [],
            "development",
        ),
    )
    loadingtest.equals(
        env,
        "index_with_dependencies",
        _INDEX_PAGE + _SUBMODULES,
        render_index("my_de", _SECTIONS, [rst.item("a", "a/index.html", "package", "``//a``", link_type = "url")], "release"),
    )
