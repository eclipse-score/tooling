..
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

Documentation Output
====================

Provenance in reports
---------------------

The pages of elements, components, units, requirements, safety analyses and
architectural views show their ``maturity`` as a stamp. Each such page starts
with the metadata field ``:score-maturity: <maturity>``, which the Sphinx
extension of the module turns into the stamp below the title. An authored page
can declare the field the same way. A view whose start page is an authored file
shows none, and ``dependability_analysis`` has no page of its own.

Every page footer states ``Generated with rules_score version <version>``, the
``score_tooling`` module version Bazel resolves. An unversioned module (local
override) has no version and is shown as ``unavailable (unversioned module)``.
Sites that do not use the ``score_theme`` footer show no such line.

Setting ``--@score_tooling//bazel/rules/rules_score:repository_url=<web url>``
points the GitHub icon to the repository. Without it the icon points to the
S-CORE organisation.

Page structure
--------------

The site of a ``dependable_element`` follows its architecture. Sections without
content are omitted:

.. code-block:: text

   Dependable element
   ├── Assumed System                   assumed system requirements, assumptions of use
   ├── Software Architectural Level
   │   ├── Feature Requirements
   │   ├── Static Design, Dynamic Design, Public API, Internal API
   │   └── Dependability Analysis
   ├── Components
   │   └── component
   │       ├── Requirements
   │       ├── Subcomponents
   │       └── Units
   │           └── unit                 design, implementation, tests
   ├── Traceability
   ├── Checklists
   └── Glossary

Cross-module dependencies
-------------------------

``sphinx_module`` and ``dependable_element`` targets reference each other via
``deps`` to produce merged HTML output:

.. code-block:: text

   <name>/html/
   ├── index.html
   ├── _static/
   ├── dependency1/     ← merged from first dep
   └── dependency2/     ← merged from second dep

The landing page of a ``dependable_element`` links the documentation of each of
its ``deps``. Only the element's own HTML build shows these links: a Sphinx
build that :doc:`embeds the element's sources <site>` omits them. They are wrapped in
``.. only:: score_standalone``; ``sphinx_module(sphinx_tags = [...])`` sets such
tags.

The HTML-merge tool used to combine dependency trees is a fixed private
implementation detail of ``sphinx_module``. It is not part of ``SphinxInfo``
and cannot be overridden.

Examples
--------

Explore complete, runnable projects in the
:doc:`examples gallery <../../getting_started/examples>`.
