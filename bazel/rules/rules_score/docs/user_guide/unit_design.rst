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

Software Unit Design
=====================

The unit design describes the **internals of one software unit**: its classes,
their members and relationships, and how they collaborate. It is modeled as
PlantUML class and sequence diagrams and passed to a ``unit_design`` target that
a ``unit`` references.

The build parses the C++ implementation of the unit with **libclang**, extracts
its classes, members and relationships, and aligns them with the PlantUML class
diagrams. The check is **one-directional**: everything the PlantUML diagrams
declare must exist in the C++ code, but C++ code that is not modeled is not
reported. Not every C++ method has to appear in the design, only what a
reviewer needs.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A reviewer must understand a unit's intention and abstraction without
      reading every source line, and must be able to trust that the diagram
      matches the code.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw PlantUML class and sequence diagrams for the unit, attach them with
      a ``unit_design`` target and reference the target from the ``unit``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      ``bazel test`` checks the diagrams against the implementation, so design
      and code cannot drift silently.

This page explains the concepts. Each topic has its own subpage, listed under
:ref:`unit-design-workflow`.

.. _unit-design-concepts:

Concepts
--------

.. _unit-design-parts:

Parts of a unit
~~~~~~~~~~~~~~~

A ``unit`` is the smallest independently verifiable element of the architecture,
see :ref:`architecture-hierarchy`. It bundles four things:

.. list-table::
   :header-rows: 1
   :widths: 20 30 50

   * - Part
     - Attribute of ``unit``
     - Meaning
   * - Design
     - ``unit_design``
     - The class and sequence diagrams of the unit, collected by a
       ``unit_design`` target. This is the subject of this guide.
   * - Implementation
     - ``implementation``
     - The source targets, for example ``cc_library``, that realise the design.
   * - Tests
     - ``tests``
     - The test targets that verify the implementation, see
       :doc:`verification`.
   * - Certified scope
     - ``additional_scope_targets``, ``additional_scope_packages``
     - Code the implementation depends on that the safety documentation also
       covers, see :doc:`unit_design/certified_scope`.

.. _unit-design-vs-architecture:

Unit design and architectural design
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The :doc:`architectural_design` shows the SEooC from outside: which components
and units exist and how they interact. The unit design opens **one** unit and
shows how it is built. Both use PlantUML and the same ``static`` / ``dynamic``
split of views.

.. list-table::
   :header-rows: 1
   :widths: 20 40 40

   * -
     - Architectural design
     - Unit design
   * - Describes
     - Components, units, interfaces and their interaction.
     - Classes, members, relationships and their collaboration inside a unit.
   * - Diagrams
     - Component diagram, API class diagrams, sequences between units.
     - Class diagrams, sequences between classes.
   * - Checked against
     - The Bazel targets of the ``dependable_element``.
     - The C++ implementation of the ``unit``.
   * - Bazel rule
     - ``architectural_design``
     - ``unit_design``

The unit design is an **abstraction**, not a 1:1 copy of the code. It conveys
the concept of the unit: the classes, relationships and behaviour a reviewer
needs to judge its intention and testability.

.. _unit-design-modeled-implemented:

Modeled and implemented unit
~~~~~~~~~~~~~~~~~~~~~~~~~~~~

As in the architecture, the unit exists twice:

- **Modeled unit**: the PlantUML diagrams passed to ``unit_design``. They state
  what the unit is *supposed* to be.
- **Implemented unit**: the source code behind ``unit(implementation = [...])``.

The **design is the contract**. Every class, member and relationship in the
design must exist in the code. Members that exist only in the code are allowed,
so you model what must be reviewed and traced and leave incidental helpers out.
How to author and wire both sides is described in :doc:`unit_design/modeling`.

.. _unit-design-views:

Views
~~~~~

Each view shows the unit from one perspective. The static view is compared with
the C++ code; the dynamic view is rendered only. Draw the static view first.

.. list-table::
   :header-rows: 1
   :widths: 12 28 30 16 14

   * - View
     - Describes
     - Checked against
     - Needs first
     - Attribute
   * - Static
     - Structure: classes, members, type aliases, enums, free functions and
       relationships.
     - The C++ implementation of the unit.
     - Nothing
     - ``static``
   * - Dynamic
     - Behaviour: calls between the classes as sequences.
     - Nothing; rendered only, see :doc:`unit_design/sequence_diagrams`.
     - Static
     - ``dynamic``

.. _unit-design-checks:

Checks
~~~~~~

The design is checked when the ``unit`` target is tested (``bazel test``). The
certified scope is checked when the ``dependable_element`` is tested. Each
subpage ends with the checks of its topic; the complete list is in
:doc:`../reference/checks`, the details in the
:doc:`validator specs <../development/validator_specs>`.

.. _unit-design-workflow:

Workflow
--------

.. steps::

   .. step:: Design the internals

      Decide which classes belong in the unit and what the design has to show.
      → :doc:`unit_design/internals`

   .. step:: Declare the certified scope

      Decide which code the unit's safety documentation covers, including
      everything the implementation pulls in transitively.
      → :doc:`unit_design/certified_scope`

   .. step:: Model and implement the unit

      Understand how the diagrams, the C++ code and the Bazel targets
      correspond, and wire them.
      → :doc:`unit_design/modeling`

   .. step:: Draw the class diagram

      Model classes, members and relationships so that they match the C++ code.
      → :doc:`unit_design/class_diagrams`

   .. step:: Describe the interactions

      Show how the classes collaborate as sequence diagrams.
      → :doc:`unit_design/sequence_diagrams`

   .. step:: Keep diagrams readable

      Split large diagrams and format them.
      → :doc:`unit_design/structuring`

   .. step:: Render the unit page

      Add prose around the diagrams and show them on the unit page.
      → :doc:`unit_design/design_pages`

.. toctree::
   :hidden:
   :maxdepth: 1

   unit_design/internals
   unit_design/certified_scope
   unit_design/modeling
   unit_design/class_diagrams
   unit_design/sequence_diagrams
   unit_design/structuring
   unit_design/design_pages

Rule reference
--------------

- :bzl:obj:`unit_design`
- :bzl:obj:`unit`
