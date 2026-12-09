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

Step 3 — Unit Design
======================

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`pencil;1em` What we do

      Describe the unit as a class diagram, implement it in C++ and declare the
      ``unit`` with ``implementation`` and ``scope``.

   .. grid-item-card:: :octicon:`light-bulb;1em` Why do we do it

      A reviewer understands the unit from the diagram without reading the
      code. The diagram is the contract the code must keep.

   .. grid-item-card:: :octicon:`verified;1em` What does it solve?

      Design that no longer matches the code; uncertified code pulled in through
      a dependency. ``bazel test //:MyUnit`` fails on design-only members, the
      dependable-element test on code outside the certified scope.

.. tab-set::
   :sync-group: diagram

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../examples/minimal/docs/class_design.puml
         :align: center
         :alt: Class design of MyUnit

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../examples/minimal/docs/class_design.puml
         :language: text
         :lines: 14-

   .. tab-item:: C++

      ``src/my_unit.h``:

      .. literalinclude:: ../../examples/minimal/src/my_unit.h
         :language: cpp
         :lines: 14-

      ``src/my_unit.cpp``:

      .. literalinclude:: ../../examples/minimal/src/my_unit.cpp
         :language: cpp
         :lines: 14-

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: libraries
         :end-before: # tutorial: test

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: unit
         :end-before: # tutorial: component

``scope`` lists code the unit certifies without naming it as ``implementation``,
here the header ``my_unit_hdr``. Without it the :ref:`scope check
<unit-certified-scope>` fails the dependable-element test, because ``MyUnit``
depends on code that no scope covers.

.. hint::

   **Other diagram types, scope details?** The
   :doc:`unit design guide <../../user_guide/unit_design>` has them, and the
   :doc:`scope check <../../reference/tools/scope_check>` the exact rules.

.. button-ref:: validation
   :ref-type: doc
   :color: primary

   Next: verification
