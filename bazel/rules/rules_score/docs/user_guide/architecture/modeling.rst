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

Modeled and Implemented Architecture
====================================

The architecture exists twice: as PlantUML diagrams (the **modeled
architecture**) and as Bazel targets (the **implemented architecture**). You
author both, and the build **checks that they describe the same structure**.
This page shows how to design the architecture so that both sides match and how
to wire it in Bazel.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      The diagrams state what the architecture is meant to be, the targets are
      what is built and tested. Only a check between them keeps the diagrams
      usable as evidence.

   .. grid-item-card:: :octicon:`tools;1em` How

      For every Bazel target (``dependable_element``, ``component``, ``unit``)
      draw a PlantUML element with the matching stereotype, the same name and
      the same parent.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A Bazel target without a PlantUML element, or the reverse, fails the
      build with a message naming the element.

.. _architecture-design-structure:

Designing the architecture
--------------------------

Design the structure once and write it down twice. The levels are explained in
:ref:`architecture-hierarchy`: the **dependable element** is the **SEooC**, the
top of the hierarchy; it contains components, which contain units.

.. steps::

   .. step:: Decide on the elements

      Cut the SEooC into components and units, see :doc:`decomposition`.

   .. step:: Draw the elements in PlantUML

      One element per level with its stereotype, nested like the hierarchy:
      ``<<SEooC>>``, ``<<component>>``, ``<<unit>>``. See :doc:`static_design`.

   .. step:: Implement the real architecture

      Create the Bazel targets: one ``dependable_element``, ``component`` or
      ``unit`` per element, with the same name and the same parent.

   .. step:: Build

      The build compares both sides and reports every difference.

The same structure, once per side. Names, nesting and stereotypes carry the
match:

.. tab-set::
   :sync-group: modeled-implemented

   .. tab-item:: PlantUML (modeled)
      :sync: modeled

      .. literalinclude:: ../../examples/minimal/docs/static_design.puml
         :language: text
         :start-at: package my_element
         :end-before: @enduml

   .. tab-item:: Bazel (implemented)
      :sync: implemented

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-at: unit(
         :end-at: )

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-at: component(
         :end-at: )

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-at: dependable_element(
         :end-at: )

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-at: architectural_design(
         :end-at: )

How a PlantUML element is matched to a Bazel target:

- The name is the last segment of the element's identifier. An ``as`` alias is a
  local key for relations and does not take part.
- The comparison ignores letter case.
- The parent path matters: ``unit_1`` under ``component_a`` and ``unit_1``
  under ``component_b`` are different elements.
- The stereotype decides the kind. An element without ``<<SEooC>>``,
  ``<<component>>`` or ``<<unit>>`` is not an architecture element and has no
  Bazel counterpart, so the matching target is reported as missing in the
  diagram.

.. _static-design-bazel:

Wiring in Bazel
---------------

``architectural_design`` lists the PlantUML diagrams (see the tab above), and
``dependable_element(architectural_design = ...)`` refers to it. Each ``unit``
and ``component`` target must match an element of the static diagram. Add
``public_api``, ``internal_api`` and ``dynamic`` lists next to ``static`` for
the other views (:doc:`interfaces`, :doc:`dynamic_design`). Each view accepts
more than one ``.puml`` file, see :doc:`splitting_diagrams`.

Decoupling the Bazel target name from the PlantUML name
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

By default the check matches a ``unit``/``component`` against the diagram by its
Bazel target name. Pass ``design_name`` to match a different name instead,
for example when the target name must follow a repository-wide convention:

.. code-block:: starlark

    unit(
        name           = "unit_1_impl",
        design_name    = "unit_1",  # matches "unit_1" in the PlantUML diagram
        unit_design    = ["//unit_1/docs:unit_design"],
        implementation = [":unit_1_lib"],
    )

Mapping reference
-----------------

.. list-table::
   :header-rows: 1
   :widths: 20 30 30 20

   * - Level
     - PlantUML (``static``)
     - Bazel
     - Parent
   * - SEooC
     - ``package`` or ``component`` with ``<<SEooC>>``
     - ``dependable_element``
     - none
   * - Component
     - ``component`` or ``package`` with ``<<component>>``
     - ``component``
     - SEooC or component
   * - Unit
     - ``component`` or ``package`` with ``<<unit>>``
     - ``unit``
     - component

Checks
------

The build compares both sides and fails on every difference. The check is
specified in the
:doc:`bazel_component validator <../../development/validator_specs/bazel_component>`.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Dependable element consistency
     - A ``<<SEooC>>`` has no ``dependable_element``, or the reverse. The
       build graph must contain exactly one top-level element.
   * - Component consistency
     - A ``<<component>>`` has no ``component`` target under the same parent,
       or the reverse.
   * - Unit consistency
     - A ``<<unit>>`` has no ``unit`` target under the same parent, or the
       reverse.
   * - Parent context
     - Name matches but the parent path differs, for example after moving an
       element into another component in one place only.
   * - Duplicate names
     - Two children of one parent share a name (ignoring case), in Bazel or in
       the diagram.
   * - Non-empty composition
     - A ``dependable_element`` or ``component`` has no nested component or
       unit.
   * - Anchoring
     - A ``<<unit>>`` sits directly under the ``<<SEooC>>``, or a
       ``<<component>>`` or ``<<unit>>`` is not nested under a SEooC or
       component.

Rule reference
--------------

- :bzl:obj:`architectural_design`
- :bzl:obj:`dependable_element`
- :bzl:obj:`component`
- :bzl:obj:`unit`
