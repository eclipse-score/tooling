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

Structuring and Formatting
==========================

A unit design that does not fit on one page is split into several files. The
build resolves the files of a view together, so the model stays whole while each
picture stays readable. Layout hints improve the look of a diagram without
changing the model.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A tidy diagram is reviewed faster. Structure belongs in the model, layout
      only in the picture.

   .. grid-item-card:: :octicon:`tools;1em` How

      Pass an overview and detail files to the same view of ``unit_design`` and
      use direction keywords and a few PlantUML layout commands.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every file stays a small diagram, and the build checks that nothing is
      lost between them. Layout does not affect the checks.

.. list-table::
   :header-rows: 1
   :widths: 30 45 25

   * - You want to
     - Do
     - See
   * - Show a large class structure in several diagrams
     - Put an overview and detail files in ``static``.
     - `Overview and detail`_
   * - Split a sequence into cast and scenarios
     - Put the participants in one file of ``dynamic``, the scenarios in
       others.
     - `Sequences`_
   * - Improve the look of one diagram
     - Use layout hints that do not change the model.
     - `Formatting hints`_

Overview and detail
-------------------

``static`` accepts several files and resolves them as one group, with the same
rules as for the architecture, see :ref:`overview-and-detail-diagrams`. Draw an
**overview** that declares the classes without a body and **detail** files that
elaborate them. A top-level class with a body in a detail file anchors onto the
bodyless class of the overview when name, element type and stereotype match, so
the detail file needs no namespace.

``unit_2`` splits its ``static`` view this way. The overview shows ``Foo`` of
``unit_1``, ``Bar`` and their dependency; the detail file elaborates ``Bar``:

.. tab-set::
   :sync-group: unit-split

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../examples/seooc/unit_2/docs/unit_2_overview.puml
         :align: center
         :alt: unit_2 overview

      .. uml:: ../../examples/seooc/unit_2/docs/unit_2_class_diagram.puml
         :align: center
         :alt: unit_2 detail

   .. tab-item:: Overview
      :sync: overview

      .. literalinclude:: ../../examples/seooc/unit_2/docs/unit_2_overview.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: Detail
      :sync: detail

      .. literalinclude:: ../../examples/seooc/unit_2/docs/unit_2_class_diagram.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/seooc/unit_2/docs/BUILD.txt
         :language: starlark
         :start-at: unit_design(

The rules for merging, the limitations and the checks are the same as for the
architecture, see :doc:`../architecture/splitting_diagrams/multiple_files`.
Class members of declarations with the same id are united; a member that is
redeclared differently fails the check.

Sequences
---------

``dynamic`` is resolved as its own group. A sequence participant is flat: its
name is its full path. Declare the participants once in a *cast* file and let
the scenario files use only the aliases and an ``activate``, so they are
detected as sequence diagrams. Activation, destruction and ``ref over`` remain
file-local.

``unit_design`` does not support ``.iuml`` fragments.

Formatting hints
----------------

Layout is for the reader; the build ignores it.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Hint
     - Effect
   * - ``-down->``, ``-up->``, ``-left->``, ``-right->`` in a relation
     - Places the target below, above, left or right of the source, for example
       ``Bar -down-> Foo : uses``. The relationship is the same.
   * - ``left to right direction``
     - Lays the diagram out horizontally; helps wide structures.
   * - ``hide empty members``
     - Removes empty compartments from classes.
   * - Notes and colors
     - Shown in the picture, ignored by the build.

Keep a diagram to what fits on a page, and show in it what the reader needs, see
:doc:`internals`. When it does not fit, split it as described above.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` All files of a view are
  passed to the same view attribute of ``unit_design``.
- :octicon:`check-circle-fill;1em;sd-text-success` Detail declarations repeat
  name, element type and stereotype of the overview.
- :octicon:`check-circle-fill;1em;sd-text-success` Every class diagram file has
  the ``class`` keyword.
- :octicon:`check-circle-fill;1em;sd-text-success` Structure is expressed with
  classes and relations, not with colors or layout.

Checks
------

Layout has no effect on the checks: a diagram that renders badly but parses is
accepted. Split diagrams are checked as one group, see
:doc:`../architecture/splitting_diagrams/multiple_files`.

Rule reference
--------------

- :bzl:obj:`unit_design`
