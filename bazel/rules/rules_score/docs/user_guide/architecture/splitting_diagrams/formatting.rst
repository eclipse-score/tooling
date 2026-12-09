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

Formatting Hints
================

Layout is for the reader; the build ignores it. These hints improve the look of
a diagram without changing the model.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A tidy diagram is reviewed faster. Layout must never be the place where
      structure is expressed.

   .. grid-item-card:: :octicon:`tools;1em` How

      Use direction keywords in relations and a few PlantUML layout commands.

   .. grid-item-card:: :octicon:`verified;1em` Result

      The same model, drawn readably. The checks are unaffected.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Hint
     - Effect
   * - ``-d-``, ``-u-``, ``-l-``, ``-r-`` in a relation
     - Draws the element below, above, left or right of the interface, for
       example ``unit_1 -l-( InternalInterface``. The binding is the same.
   * - ``left to right direction``
     - Lays the diagram out horizontally; helps wide structures.
   * - ``hide empty members``
     - Removes empty compartments from classes and interfaces.
   * - Notes and colors
     - Shown in the picture, ignored by the build.

Keep a diagram to what fits on a page. When it does not, split it
(:doc:`multiple_files`) or, for sequences, move inner behaviour to a deeper
diagram (:doc:`sequence_detail_levels`).

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Structure is expressed with
  stereotypes and nesting, not with colors or layout.
- :octicon:`check-circle-fill;1em;sd-text-success` One diagram fits on one page;
  larger ones are split.
- :octicon:`check-circle-fill;1em;sd-text-success` Relation directions give a
  stable, readable layout.

Checks
------

None: layout has no effect on the checks. A diagram that renders badly but
parses is accepted.

Rule reference
--------------

- :bzl:obj:`architectural_design`
