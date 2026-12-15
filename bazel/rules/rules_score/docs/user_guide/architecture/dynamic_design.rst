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

Dynamic Design
==============

The dynamic view describes **behavioural aspects**: sequences of interactions
between the elements of the static design. Sequence diagrams are validated
against the static design and the public and internal API, so declare those
first (:doc:`static_design`, :doc:`interfaces`).

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Structure alone does not show how requirements are realised. Scenarios
      show who calls whom, and the build keeps them consistent with the
      declared structure and interfaces.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw one PlantUML sequence diagram per scenario using the elements of the
      static design, and list the files in ``architectural_design.dynamic``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every participant and call resolves to an element and an interface
      method of the architecture.

Writing a sequence diagram
--------------------------

.. steps::

   .. step:: Declare the participants

      One lifeline per element of the scenario. Use the name of the element in
      the static design (or an alias), see the notation below.

   .. step:: Draw the calls

      Each call between two elements names a method of an interface that the
      caller requires and the callee provides, see :ref:`sequence-calls`.

   .. step:: List the file in ``dynamic``

      See Bazel below. Large scenarios are split and refined, see
      :doc:`splitting_diagrams`.

.. tab-set::
   :sync-group: diagram

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../examples/seooc/design/get_number_unit.puml
         :align: center
         :alt: SEooC example dynamic sequence

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../examples/seooc/design/get_number_unit.puml
         :language: text
         :start-at: @startuml

Bazel
~~~~~

.. code-block:: starlark

    architectural_design(
        name    = "my_arch",
        static  = ["static_design.puml"],
        dynamic = ["get_number_unit.puml"],
    )

Notation
--------

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - You write
     - The build understands
   * - ``participant X``
     - A unit, or a component or SEooC shown as a black box.
   * - ``actor X``
     - The environment of the SEooC. Its calls to the SEooC are checked against
       the public API, see :doc:`interfaces/public_api`.
   * - ``participant X <<external>>``
     - An element outside the architecture; its calls are not checked.
   * - ``A -> B : Name(params)``
     - Synchronous call. The method is the text before ``(``.
   * - ``A ->> B : Name(params)``
     - Asynchronous call, no reply.
   * - ``B --> A``
     - Reply. ``return``, ``activate`` and ``deactivate`` close the call as
       well.
   * - ``A -> B **`` / ``A -> B !!``
     - Create and delete a participant.
   * - ``[-> A : Name()`` / ``A ->] : Name()``
     - Call coming from or leaving to the outside of the diagram (gate).
   * - ``alt`` / ``opt`` / ``loop`` / ``par`` / ``break``
     - Control structures; their cases are analysed separately.
   * - ``ref over A, B : arch-ref name``
     - Refinement by another diagram, see :ref:`sequence-arch-ref`.
   * - ``!include fragment.iuml``
     - Shared steps, see :ref:`sequence-fragments`.

Callbacks, which are calls from the SEooC to an actor, are described in
:doc:`interfaces/callbacks`.

.. _sequence-calls:

Calls between elements
----------------------

A call between two elements of the SEooC names a method of an interface that the
caller requires and the callee provides. In ``get_number_unit.puml``,
``unit_1 -> unit_2 : GetData()`` resolves to ``InternalInterface.GetData``
declared in :doc:`interfaces/internal_api`:

.. tab-set::
   :sync-group: internal-sequence

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../examples/seooc/design/get_number_unit.puml
         :align: center
         :alt: unit_1 calls GetData of InternalInterface on unit_2

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../examples/seooc/design/get_number_unit.puml
         :language: text
         :start-at: actor App
         :end-at: deactivate unit_1

The same rule applies on every level:

- A call from an actor to the SEooC uses a method of a **public** interface
  the SEooC provides.
- A call between two elements inside the SEooC uses a method of an **internal**
  interface that the caller requires and the callee provides.
- A call from the SEooC to an actor is a **callback**.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every participant is an
  element of the static design, an ``actor`` or an ``<<external>>``.
- :octicon:`check-circle-fill;1em;sd-text-success` Every call names a declared
  interface method.
- :octicon:`check-circle-fill;1em;sd-text-success` Synchronous calls are
  closed by a reply.
- :octicon:`check-circle-fill;1em;sd-text-success` Every method of the internal
  API is called in at least one diagram.
- :octicon:`check-circle-fill;1em;sd-text-success` The diagram is listed in
  ``dynamic``.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Identifier consistency
     - A participant matches no element of the static design, or a unit of the
       static design appears in no sequence participant.
   * - Interface-connection consistency
     - Two participants call each other but no interface connects them in the
       static design, or two units connected by an interface have no call
       between them.
   * - Method name
     - A call names a method not declared on a shared interface.
   * - Consumer and provider role
     - The caller does not require, or the callee does not provide, the
       interface of the called method.
   * - Interface coverage
     - A method of the internal API is called in no diagram.
   * - Actor to SEooC boundary
     - An actor calls a method that is not part of the public API.

The details are in :doc:`interfaces/public_api`, :doc:`interfaces/internal_api`
and the
:doc:`validator specification <../../development/validator_specs/component_sequence>`.

.. _sequence-fragments:

Reusing diagram parts
---------------------

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Scenarios often share the same steps, such as a handshake.

   .. grid-item-card:: :octicon:`tools;1em` How

      Put the steps in a ``.iuml`` fragment, ``!include`` it and list it in the
      view.

   .. grid-item-card:: :octicon:`verified;1em` Result

      One definition is shared by all diagrams; errors name the fragment's own
      file and line.

A diagram can ``!include`` a fragment, a ``.iuml`` file of statements without
``@startuml``, to share them between diagrams. List the fragment in any view.
The path of a directive is relative to the directory of the file holding it,
not to the workspace root. The sample SEooC shares the ``GetData`` exchange of
``subdiagrams/get_data.iuml`` between two scenarios:

.. tab-set::
   :sync-group: fragment

   .. tab-item:: Fragment
      :sync: fragment

      .. literalinclude:: ../../examples/seooc/design/subdiagrams/get_data.iuml
         :language: text
         :start-at: unit_1 -> unit_2

   .. tab-item:: Scenario
      :sync: scenario

      .. literalinclude:: ../../examples/seooc/design/dynamic_design.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: Scenario with loop
      :sync: loop

      .. literalinclude:: ../../examples/seooc/design/dynamic_polling.puml
         :language: text
         :start-at: @startuml

.. code-block:: starlark

    architectural_design(
        name    = "my_arch",
        dynamic = [
            "sequence.puml",
            "subdiagrams/handshake.iuml",
        ],
    )

A ``.iuml`` file is not a diagram: it is neither parsed on its own nor
documented, and diagrams of every view may include it. It must be a source file.
A fragment of the target's repository must be in the package of the target or
below it, as must every ``.puml`` of that repository in a view that holds
fragments. Views may list files of other repositories, so a SEooC can span
several repositories; a diagram may include fragments of its own repository
only. An error inside it names its own file and line.
``unit_design`` does not support fragments.

Rule reference
--------------

- :bzl:obj:`architectural_design`
