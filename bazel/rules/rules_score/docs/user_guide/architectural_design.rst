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

Architectural Design
=====================

The architectural design describes how the SEooC is built: which components and
units exist, which interfaces they offer and use, and how they interact. It is
modeled as PlantUML diagrams, one per *view*, and passed to an
``architectural_design`` target. The build checks every view against the Bazel
targets that implement it and against the other views.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Requirements, safety analysis and tests need a stable structure to refer
      to. Diagrams that drift from the code stop being evidence.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw one PlantUML diagram per view, list them in
      ``architectural_design`` and reference the target from
      ``dependable_element``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Structure, interfaces and behaviour are consistent with each other and
      with the implemented Bazel targets. A mismatch fails ``bazel test``.

This page explains the concepts. Each topic has its own subpages, listed under
:ref:`architecture-workflow`.

.. _architecture-concepts:

Concepts
--------

.. _architecture-hierarchy:

Hierarchy
~~~~~~~~~

Software in ``rules_score`` is structured in three levels. Every level exists
twice, see :ref:`architecture-modeled-implemented` below: as a Bazel target (the
*implemented* architecture) and as a stereotyped element in the PlantUML static
design (the *modeled* architecture).

.. list-table::
   :header-rows: 1
   :widths: 20 20 20 40

   * - Level
     - Bazel rule
     - PlantUML stereotype
     - Meaning
   * - SEooC (*dependable element*)
     - ``dependable_element``
     - ``<<SEooC>>``
     - The complete Safety Element out of Context: the delivered element and
       the boundary of the architecture. There is exactly one per architecture.
       *Dependable element* is the Bazel name, *SEooC* the PlantUML name for
       the same thing.
   * - Component
     - ``component``
     - ``<<component>>``
     - Groups units that together realise one feature or one internal
       interface. Owns component requirements and integration tests.
   * - Unit
     - ``unit``
     - ``<<unit>>``
     - The smallest independently verifiable element: implementation and unit
       tests.

::

    dependable_element   (SEooC — complete Safety Element out of Context)
    └── component        (groups units; owns component-level integration tests and requirements)
        ├── unit         (smallest independently verifiable architectural element: implementation + unit tests)
        └── component    (components can be nested for deeper hierarchies)
            └── unit

Two rules apply:

- A ``unit`` must always be wrapped in a ``component``. A ``unit`` listed
  directly in ``dependable_element.components``, or a ``<<unit>>`` directly under
  the ``<<SEooC>>``, is an error.
- A ``component`` can be nested: it may contain other components as well as
  units, to any depth.

How to choose between the levels is covered in :doc:`architecture/decomposition`.

.. _architecture-modeled-implemented:

Modeled and implemented architecture
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

- **Modeled architecture**: the PlantUML diagrams passed to
  ``architectural_design`` (``static``, ``public_api``, ``internal_api``,
  ``dynamic``). It states what the architecture is *supposed* to be.
- **Implemented architecture**: the Bazel targets that are compiled and tested.
  ``unit(implementation = [...])`` wraps the source files,
  ``component(components = [...])`` groups the units and
  ``dependable_element(components = [...])`` assembles the SEooC.

Both are authored independently, so they can drift apart. ``bazel test`` of the
``dependable_element`` **checks the modeled against the implemented
architecture**: every component or unit in ``dependable_element.components``
must appear under the same name in the static diagram, and vice versa. A
mismatch fails the test. The other views are
checked against the static design and against each other. How to design and
wire both sides is described in :doc:`architecture/modeling`.

.. _architecture-views:

Views
~~~~~

Each view shows the design from one perspective and is validated on its own.
Later views build on earlier ones, so draw them in this order.

.. list-table::
   :header-rows: 1
   :widths: 12 30 26 18 14

   * - View
     - Describes
     - Checked against
     - Needs first
     - Attribute
   * - Static
     - Structure: which components and units exist, how they nest and which
       interfaces they bind.
     - The Bazel targets of the ``dependable_element``.
     - Nothing
     - ``static``
   * - Public API
     - The interfaces the SEooC offers to its environment.
     - The static design; the safety analysis (each method is linked from
       ``FailureMode.interface``).
     - Static
     - ``public_api``
   * - Internal API
     - The interfaces between components and units inside the SEooC.
     - The static design.
     - Static
     - ``internal_api``
   * - Dynamic
     - Behaviour: sequences, state transitions and activity flows.
     - The static design and the public and internal API.
     - Static, APIs
     - ``dynamic``

.. _architecture-safety:

Interfaces and the safety analysis
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The **public API is the basis of the software safety analysis**. Every public
method is an entry point through which failures reach the user of the SEooC, so
the build generates one ``ApiMethod`` record per method and requires a
``FailureMode`` that refers to it. The internal API creates no records; it keeps
units testable in isolation and checks the behaviour. See
:doc:`architecture/interfaces` and :doc:`dependability_analysis`.

.. _architecture-checks:

Checks
~~~~~~

``bazel test //pkg:<architectural_design>`` runs the checks of the design
views; ``bazel build`` of an ``architectural_design`` builds only its verdict
executable. The ``dependable_element`` test checks the static view against the
Bazel tree. Each subpage ends with the checks of its topic;
the complete list is in :doc:`../reference/checks`, the details in the
:doc:`validator specs <../development/validator_specs>`.

.. _architecture-workflow:

Workflow
--------

.. steps::

   .. step:: Decide on components and units

      Cut the SEooC into components and units.
      → :doc:`architecture/decomposition`

   .. step:: Model and implement the structure

      Understand how diagram elements and Bazel targets correspond.
      → :doc:`architecture/modeling`

   .. step:: Draw the static design

      Draw the structure with stereotypes and bind its interfaces.
      → :doc:`architecture/static_design`

   .. step:: Declare the interfaces

      Declare the public and the internal API that the static design binds.
      → :doc:`architecture/interfaces`

   .. step:: Describe the interactions

      Show scenarios as sequence diagrams.
      → :doc:`architecture/dynamic_design`

   .. step:: Keep diagrams readable

      Split large diagrams, refine sequences and format them.
      → :doc:`architecture/splitting_diagrams`

   .. step:: Render the pages

      Combine diagrams and prose into HTML pages.
      → :doc:`architecture/diagram_pages`

.. toctree::
   :hidden:
   :maxdepth: 1

   architecture/decomposition
   architecture/modeling
   architecture/static_design
   architecture/interfaces
   architecture/dynamic_design
   architecture/splitting_diagrams
   architecture/diagram_pages

Rule reference
--------------

- :bzl:obj:`architectural_design`
- :bzl:obj:`dependable_element`
