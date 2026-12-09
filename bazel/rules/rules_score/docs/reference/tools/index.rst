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

Tool Reference
==============

Explore the tools that :doc:`../../development/tooling_architecture` wires together.

.. grid:: 1 1 2 2
   :gutter: 3

   .. grid-item-card:: Manual analysis
      :link: manual_analysis
      :link-type: doc

      Capture reviews alongside automated checks.

   .. grid-item-card:: AI checker
      :link: ai_checker
      :link-type: doc

      Assess requirement quality.

   .. grid-item-card:: External tools
      :link: external_tools
      :link-type: doc

      Meet Bazel, TRLC and LOBSTER.

   .. grid-item-card:: PlantUML parser
      :link: plantuml_parser
      :link-type: doc

      Turn diagrams into structured models.

   .. grid-item-card:: Validation core
      :link: validation_core
      :link-type: doc

      Check diagrams for consistency.

   .. grid-item-card:: Clickable PlantUML
      :link: clickable_plantuml
      :link-type: doc

      Link diagrams to deeper views.

   .. grid-item-card:: Scope check
      :link: scope_check
      :link-type: doc

      Check implementation dependencies.

   .. grid-item-card:: LOBSTER Bazel
      :link: lobster_bazel
      :link-type: doc

      Trace work products through Bazel.

   .. grid-item-card:: Test case coverage
      :link: test_case_coverage
      :link-type: doc

      Inspect coverage locks and data flow.

.. toctree::
   :hidden:
   :maxdepth: 1
   :caption: Workflow

   manual_analysis

.. toctree::
   :hidden:
   :maxdepth: 1
   :caption: Requirements

   ai_checker
   external_tools

.. toctree::
   :hidden:
   :maxdepth: 1
   :caption: Architecture

   plantuml_parser
   validation_core
   Clickable PlantUML <clickable_plantuml>
   scope_check

.. toctree::
   :hidden:
   :maxdepth: 1
   :caption: Tracing

   lobster_bazel
   test_case_coverage
