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

.. _unit-sequence-diagrams:

Sequence Diagrams
=================

The sequence diagram is the **dynamic view** of the unit design. It shows the
calls between the classes of the unit, not every C++ statement. Participant and
operation names should resolve to the elements of the class diagram.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A sequence shows how the unit's classes collaborate, and which operations
      of the class diagram are used. It is documentation: ``bazel test`` of the
      unit does not check it.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw calls and replies between participants named after the classes,
      list the file in ``unit_design.dynamic`` and use the patterns below.

   .. grid-item-card:: :octicon:`verified;1em` Result

      The sequence is rendered in the unit documentation, with calls that name
      operations of the class design.

.. _unit-sequence-validation:

Modeling rules
--------------

``bazel test`` of a ``unit`` compares the class design with the C++ code. It
does not read the sequence diagrams; they are rendered only. The rules below
are the conventions that the :doc:`class design sequence specification
</development/validator_specs/class_design_sequence>` defines for a sequence
against the class design. A sequence is never compared with the C++ code
directly.

For each participant and each call:

.. list-table::
   :header-rows: 1
   :widths: 25 45 30

   * - Element
     - Check
     - Skipped
   * - Participant
     - It names exactly one class of the class design. A qualified name must
       equal the class name, a plain name must match the last segment of exactly
       one class. The alias is only a local handle.
     - Actors and ``<<external>>`` participants.
   * - Call
     - The target class declares an operation of that name, or inherits an
       accessible one from a base class or interface. A private inherited
       operation does not count. Self-calls are checked the same way.
     - Replies, create and destroy messages, calls to actors and
       ``<<external>>`` participants.

Only the **name** of the operation matters. The following is not modeled:

- Arguments of a call: number, names and types. ``Run(1, 2)`` is accepted
  for ``Run(x : int)``.
- Overloads: a call is valid when any overload of that name exists.
- Return values and replies.
- Order, branches and loops of the calls, and whether the C++ body of a method
  really makes the call. Sequence diagrams state the intended collaboration,
  they are not extracted from or compared with the implementation bodies.

Pick the pattern for what you want to model:

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - You want to model
     - See
   * - A call, an asynchronous call or a reply
     - `Calls and replies`_
   * - A call to an inherited method
     - `Inherited methods`_
   * - Creation and destruction of an object
     - `Object lifetime`_
   * - An actor, external participant, gate or callback
     - `Environment, gates and callbacks`_
   * - Branches, loops and deeper detail
     - `Control flow and detail`_

Calls and replies
-----------------

Use ``A -> B : Run()`` for a synchronous call and ``A ->> B : Run()`` for
an asynchronous one. A self-call uses the same lifeline at both ends; a static
method uses its class lifeline. A dashed ``B --> A : result`` or ``return``
is a reply, not an API call.

The checks match operation names, not overload signatures. Omit template
arguments in call labels (``Find(key)``, not ``Find<Key>(key)``); operators
keep their names, including ``operator()``. For a namespaced class, declare
``participant "pkg::Repository" as repository`` and use the alias in messages.

Inherited methods
-----------------

An inherited public method can be called on the derived participant. Cyclic
inheritance does not hang the lookup; each class is visited once.

.. tab-set::
   :sync-group: view

   .. tab-item:: Class design
      :sync: class

      .. literalinclude:: ../../patterns/class_design_sequence/positive_participant_multilevel_inherited_method_match/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Sequence
      :sync: sequence

      .. literalinclude:: ../../patterns/class_design_sequence/positive_participant_multilevel_inherited_method_match/sequence_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/class_design_sequence/positive_participant_multilevel_inherited_method_match/sequence_diagram.puml

   .. tab-item:: Cycle
      :sync: cycle

      .. literalinclude:: ../../patterns/class_design_sequence/positive_participant_inheritance_cycle/class_diagram.puml
         :language: text
         :lines: 14-

      .. literalinclude:: ../../patterns/class_design_sequence/positive_participant_inheritance_cycle/sequence_diagram.puml
         :language: text
         :lines: 14-

Object lifetime
---------------

The ``**`` suffix marks a create message; its label is not matched against an
API. A ``create`` statement starts a lifeline but does **not** make the next
message a create message: that call is checked normally. Use ``!!`` or
``destroy`` to show destruction.

.. tab-set::
   :sync-group: lifetime

   .. tab-item:: Create message
      :sync: message

      .. literalinclude:: ../../patterns/sequence_design/positive_create_message/sequence_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Create statement
      :sync: statement

      .. literalinclude:: ../../patterns/sequence_design/positive_create_statement/sequence_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/sequence_design/positive_create_message/sequence_diagram.puml

Environment, gates and callbacks
--------------------------------

Actors and ``<<external>>`` participants are not classes of the unit. They are
skipped as participants, and a call **to** them is not checked. A call **from**
them to a class of the unit is checked like any other. Asynchronous calls
(``->>``) to a unit class are checked; replies (``-->``) are not.

.. tab-set::
   :sync-group: view

   .. tab-item:: Class design
      :sync: class

      .. literalinclude:: ../../patterns/class_design_sequence/positive_participant_skipped_messages/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Sequence
      :sync: sequence

      .. literalinclude:: ../../patterns/class_design_sequence/positive_participant_skipped_messages/sequence_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/class_design_sequence/positive_participant_skipped_messages/sequence_diagram.puml

Gates and callbacks belong to the architectural design, where they are checked
against the public API; see :doc:`../architecture/dynamic_design` and
:doc:`../architecture/interfaces/callbacks`.

Control flow and detail
-----------------------

Use ``alt`` for if/else, ``opt`` for an optional branch and ``loop`` for a
loop. The rules apply to calls in these branches, as well as in ``par`` and
``break``. Calls inside ``critical`` are not covered.

In the architectural design a component or SEooC lifeline can stand for its
contained units as a black box; it does not cover the connections between those
units. To show the inside, :ref:`zoom into a call <sequence-zoom>` or
:ref:`link a same-level detail <sequence-same-level>`. The architectural
sequences are described in :doc:`../architecture/dynamic_design`.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every participant is a class of
  the class diagram.
- :octicon:`check-circle-fill;1em;sd-text-success` Every call names an operation
  that the target class declares or inherits.
- :octicon:`check-circle-fill;1em;sd-text-success` A namespaced class is declared
  with its qualified name and used by its alias.
- :octicon:`check-circle-fill;1em;sd-text-success` Template arguments are omitted
  in call labels.

Checks
------

``bazel test`` of the ``unit`` does not run a sequence check yet. The
specifications below define the rules that a sequence follows.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Rule
     - Violated when
   * - Participant-class consistency
     - A participant matches no class of the design, or several classes.
   * - Message-operation consistency
     - A call targets a class that neither declares nor accessibly inherits the
       operation. Replies, create and delete messages are not matched.

See the :doc:`class design sequence specification
</development/validator_specs/class_design_sequence>` and the
:doc:`sequence design specification </development/validator_specs/sequence_design>`
for the drawing rules.

Rule reference
--------------

- :bzl:obj:`unit_design`
