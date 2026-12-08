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

Splitting and Formatting Diagrams
=================================

A diagram that no longer fits on a screen is hard to review. Instead of
squeezing it, split it: the build reads all files of a view *together* and
keeps them consistent. This page explains the options; the subpages show how.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Large architectures and long scenarios need several readable diagrams.
      Splitting must not cost consistency.

   .. grid-item-card:: :octicon:`tools;1em` How

      Pass several ``.puml`` files to one view, relate sequence diagrams by
      zoom or refinement, and use layout hints for the rest.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every file stays a small diagram, and the build checks that nothing is
      lost between them.

.. list-table::
   :header-rows: 1
   :widths: 30 45 25

   * - You want to
     - Do
     - Page
   * - Show a large structure or API in several diagrams
     - Put an overview and detail files in the same view.
     - :doc:`splitting_diagrams/multiple_files`
   * - Show the inside of a sequence call, or refine a case
     - Link sequence diagrams by zoom, same-level detail or ``arch-ref``.
     - :doc:`splitting_diagrams/sequence_detail_levels`
   * - Improve the look of one diagram
     - Use layout hints that do not change the model.
     - :doc:`splitting_diagrams/formatting`

.. toctree::
   :hidden:
   :maxdepth: 1

   splitting_diagrams/multiple_files
   splitting_diagrams/sequence_detail_levels
   splitting_diagrams/formatting

Rule reference
--------------

- :bzl:obj:`architectural_design`
