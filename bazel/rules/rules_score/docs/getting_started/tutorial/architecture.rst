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

Step 2 — SW Architectural Design
================================

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`pencil;1em` What we do

      Draw the static design and the public API in PlantUML. Mirror them in
      ``architectural_design``, ``component`` and ``unit`` targets.

   .. grid-item-card:: :octicon:`light-bulb;1em` Why do we do it

      Structure and boundary are agreed before code exists. The public API is
      the interface the safety analysis examines.

   .. grid-item-card:: :octicon:`verified;1em` What does it solve?

      Diagram and build structure drifting apart; no defined interface to
      analyse. ``bazel test`` of the element fails when a target is missing in
      the diagram or the reverse.

Static design
-------------

Draw the structure first: a dependable element contains a component, which
contains a unit. The Bazel targets must match the diagram's names and nesting.

.. tab-set::

   .. tab-item:: Rendered

      .. uml:: ../../examples/minimal/docs/static_design.puml
         :align: center
         :alt: Static design of the minimal example

   .. tab-item:: PlantUML

      .. literalinclude:: ../../examples/minimal/docs/static_design.puml
         :language: text
         :lines: 14-

   .. tab-item:: BUILD

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: architecture
         :end-before: # tutorial: libraries
         :emphasize-lines: 5

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: component
         :end-before: # tutorial: safety

The ``component`` lists its component requirements and, so that
``derived_from`` resolves, the feature requirements above them.
``test_case_coverage_lock`` records the test coverage claim (:doc:`validation`).

Public API
----------

The public API is the interface the element exposes. Each public method becomes
an ``ApiMethod`` record that failure modes reference in the
:doc:`safety analysis <safety_analysis>`. ``package`` names the TRLC package of
these records; both attributes are set in the ``architectural_design``.

.. tab-set::

   .. tab-item:: Rendered

      .. uml:: ../../examples/minimal/docs/public_api.puml
         :align: center
         :alt: Public API of the minimal example

   .. tab-item:: PlantUML

      .. literalinclude:: ../../examples/minimal/docs/public_api.puml
         :language: text
         :lines: 14-

   .. tab-item:: BUILD

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: architecture
         :end-before: # tutorial: libraries
         :emphasize-lines: 3,4

.. hint::

   **Dynamic views, internal APIs, nested components?** The
   :doc:`architecture guide <../../user_guide/architectural_design>` covers
   every view.

.. button-ref:: unit_design
   :ref-type: doc
   :color: primary

   Next: unit design
