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

Sequence Detail Levels
======================

One scenario can be spread over several sequence diagrams. The build links them
and checks that no call is lost. There are three ways to relate diagrams:

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      An overview stays readable only if it hides inner behaviour. A deeper
      diagram shows it without overloading the overview.

   .. grid-item-card:: :octicon:`tools;1em` How

      Repeat a call as the first call of a second diagram (zoom, same level) or
      name the refining diagram in a ``ref`` box (``arch-ref``).

   .. grid-item-card:: :octicon:`verified;1em` Result

      The build links the diagrams, and the call label or box text links to the
      deeper diagram in the rendered documentation.

.. list-table::
   :header-rows: 1
   :widths: 24 46 30

   * - Mechanism
     - Use when
     - Marker
   * - :ref:`Zoom <sequence-zoom>`
     - You show the inside of a call to the SEooC, a component or a unit, one
       level deeper.
     - None; matched by the first call.
   * - :ref:`Same level <sequence-same-level>`
     - You add calls to a call without descending a level.
     - None; ``score-window-end`` for asynchronous calls.
   * - :ref:`Refine a case <sequence-arch-ref>`
     - You refine one part of a diagram, for example each case of an ``alt``.
     - ``ref over ... : arch-ref <name>``

.. _sequence-zoom:

Zoom into a black box
---------------------

A call to a SEooC, component or unit can be zoomed: a second sequence diagram
repeats the call one level deeper and shows the inside. There is no marker. The
build links the two diagrams because the first call of the deeper diagram has
the same sender, the same method and a receiver that is a direct child of the
receiver above. The deeper diagram can be in any ``architectural_design`` of the
same ``dependable_element``, which checks the zoom rules below.

The nesting comes from the static design:

.. code-block:: text

    package safety_software_seooc_example <<SEooC>> {         ' level 0
        component component_example <<component>> {           ' level 1: child of the SEooC
            component unit_1 <<unit>>                         ' level 2: child of component_example
        }
    }

Three diagrams show the same call at three levels. The parts that have to match
are the sender (``App``), the method (``GetNumber``) and the receiver one level
deeper:

.. tab-set::
   :sync-group: zoom

   .. tab-item:: Level 0
      :sync: l0

      .. uml:: ../../../examples/seooc/design/get_number_seooc.puml
         :align: center
         :alt: GetNumber at SEooC level

      .. literalinclude:: ../../../examples/seooc/design/get_number_seooc.puml
         :language: text
         :start-at: actor App
         :end-before: @enduml

   .. tab-item:: Level 1
      :sync: l1

      .. uml:: ../../../examples/seooc/design/get_number_component.puml
         :align: center
         :alt: GetNumber at component level

      .. literalinclude:: ../../../examples/seooc/design/get_number_component.puml
         :language: text
         :start-at: actor App
         :end-before: @enduml

   .. tab-item:: Level 2
      :sync: l2

      .. uml:: ../../../examples/seooc/design/get_number_unit.puml
         :align: center
         :alt: GetNumber at unit level

      .. literalinclude:: ../../../examples/seooc/design/get_number_unit.puml
         :language: text
         :start-at: actor App
         :end-before: @enduml

Each level keeps the exit to ``Platform`` and the reply to ``App`` of the level
above.

Compared with ``App -> safety_software_seooc_example : GetNumber()``, these
first calls do not zoom into it:

.. code-block:: text

    App -> component_example : Fetch()             ' other method
    Client -> component_example : GetNumber()      ' other sender
    App -> sub_component_example : GetNumber()     ' grandchild, not a direct child

For a zoom the following rules apply:

- The call that zooms shall be the first call of its diagram.
- Every call the black box makes to an element outside it or to its environment
  (``Log()`` to ``Platform`` above) shall also appear in at least one zooming
  diagram, so nothing is lost when zooming in. Ordinary and method-template
  arguments must have equal counts and match item by item in the overview-to-detail
  direction.
- A zooming diagram shall not use architecture elements outside the zoomed
  element, except the sender, the partners shown in the overview (``App``,
  ``Platform``) and the elements those partners call, and not the zoomed
  element itself.
- Close each synchronous zoomed call (``->``) with ``-->``, ``return`` (after a
  call with ``++`` or an ``activate``) or ``deactivate``, in the overview and in
  each zooming diagram. A call inside it needs a reply only if it is zoomed
  itself; calls to the environment need no reply. An asynchronous call
  (``->>``) needs no reply.

In the rendered documentation the label of the zoomed call (``GetNumber()`` in
``get_number_seooc.puml``) links to the zooming diagram. The arrow and the
lifeline are not clickable, and a call from an ``!include`` fragment gets no
link. A zooming diagram that does not pass these rules is reported and not
linked. The ``dependable_element`` computes the links into
``diagram_links.json``.

.. _sequence-same-level:

Show more detail at the same level
----------------------------------

A call with no calls from its receiver or descendants in its window can link to
another diagram that repeats the same sender, receiver, non-empty method and
synchronous or asynchronous call kind as its first call, and adds calls from the
receiver or its descendants inside that window. The sample SEooC has
``get_number_unit_overview.puml`` and, as the detail, ``get_number_unit.puml``:

.. tab-set::
   :sync-group: same-level

   .. tab-item:: Overview
      :sync: overview

      .. uml:: ../../../examples/seooc/design/get_number_unit_overview.puml
         :align: center
         :alt: GetNumber, overview

      .. literalinclude:: ../../../examples/seooc/design/get_number_unit_overview.puml
         :language: text
         :start-at: actor App
         :end-before: @enduml

   .. tab-item:: Detail
      :sync: detail

      .. uml:: ../../../examples/seooc/design/get_number_unit.puml
         :align: center
         :alt: GetNumber, detail

      .. literalinclude:: ../../../examples/seooc/design/get_number_unit.puml
         :language: text
         :start-at: actor App
         :end-before: @enduml

- Participants are matched by identity, not alias.
- Entry argument counts must match, including zero, and each overview argument
  must match the corresponding detail argument. Matching is directional:
  ``value`` matches ``ns::value``, but not conversely. A detail whose arguments
  differ is not a refinement and is not reported.
- Synchronous windows must close in both diagrams. Unclosed windows are not
  linked and do not cause same-level closure findings.
- The detailed receiver stays visible and may call other architecture elements;
  normal sequence and API checks still apply.
- Two windows without receiver-originated calls, or two with such calls, are not
  linked at the same level. Zoom findings of the same call do not remove a
  same-level link.

An asynchronous call (``->>``) has no reply, so each diagram ends its window with
``ref over Receiver : score-window-end`` on every path; replies and
``deactivate`` do not replace it. The documentation build hides a marker written
on one line:

.. tab-set::
   :sync-group: async

   .. tab-item:: Overview
      :sync: overview

      .. uml:: ../../../examples/seooc/design/get_data_async_overview.puml
         :align: center
         :alt: Asynchronous GetData, overview

      .. literalinclude:: ../../../examples/seooc/design/get_data_async_overview.puml
         :language: text
         :start-at: participant unit_1
         :end-before: @enduml

   .. tab-item:: Detail
      :sync: detail

      .. uml:: ../../../examples/seooc/design/get_data_async.puml
         :align: center
         :alt: Asynchronous GetData, detail

      .. literalinclude:: ../../../examples/seooc/design/get_data_async.puml
         :language: text
         :start-at: participant unit_1
         :end-before: @enduml

A call into the receiver from an element that the window called is a callback
and does not count as a second call. Entries in different cases of one ``alt``
with ``else`` do not overlap.

.. _sequence-arch-ref:

Refine an ``alt`` case
----------------------

To refine one part of a diagram, e.g. each case of an ``alt``, put a reference
box naming the refining diagram by its ``@startuml`` name:

.. tab-set::
   :sync-group: arch-ref

   .. tab-item:: Overview
      :sync: overview

      .. uml:: ../../../examples/seooc/design/get_data_variants.puml
         :align: center
         :alt: GetData with one refinement per alt case

      .. literalinclude:: ../../../examples/seooc/design/get_data_variants.puml
         :language: text
         :start-at: participant unit_1
         :end-before: @enduml

   .. tab-item:: Case "cached"
      :sync: cached

      .. uml:: ../../../examples/seooc/design/get_data_cached.puml
         :align: center
         :alt: Refinement of the cached case

      .. literalinclude:: ../../../examples/seooc/design/get_data_cached.puml
         :language: text
         :start-at: participant unit_2
         :end-before: @enduml

   .. tab-item:: Case "not cached"
      :sync: live

      .. uml:: ../../../examples/seooc/design/get_data_live.puml
         :align: center
         :alt: Refinement of the not cached case

      .. literalinclude:: ../../../examples/seooc/design/get_data_live.puml
         :language: text
         :start-at: participant unit_2
         :end-before: @enduml

- The named diagram shall exist once, use only architecture elements inside the
  participants of ``ref over`` (this includes the diagrams it refers to in turn)
  and not lead back to the referring diagram.
- When one case of an ``alt`` holds an ``arch-ref``, every other case with calls
  shall hold one too. An ``alt`` without ``else`` is read as ``opt`` and is not
  checked.
- The calls behind an ``arch-ref`` are not calls of the enclosing diagram: they
  count as exits and calls of a zoom window, not of a same-level window.
- In the rendered documentation the box text links to the named diagram; this
  also holds for a box whose text stands on its own line (``ref over A, B`` /
  ``arch-ref name`` / ``end ref``). A box written in an ``!include`` fragment or
  inside ``critical`` is not linked.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` The deeper diagram repeats
  sender, method and kind of the call, and its receiver is a direct child.
- :octicon:`check-circle-fill;1em;sd-text-success` Every exit of the overview
  call appears in a zooming diagram.
- :octicon:`check-circle-fill;1em;sd-text-success` Synchronous windows are
  closed, asynchronous ones end with ``score-window-end``.
- :octicon:`check-circle-fill;1em;sd-text-success` Every case of an ``alt`` with
  calls has an ``arch-ref``, or none has.
- :octicon:`check-circle-fill;1em;sd-text-success` Each named ``arch-ref``
  diagram exists exactly once.

Checks
------

Findings of sequence refinement show the enclosing groups (for example
``loop "for all fields" > case "setter"``) as ``sequence context``;
``ZoomExitMissing`` shows the groups of the overview call as ``overview
context``.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check (finding)
     - Fails when
   * - ``ZoomExitMissing``
     - An exit of the overview call appears in no zooming diagram.
   * - ``ZoomParticipantOutsideContainer``
     - A zooming diagram uses an element outside the zoomed element and its
       overview partners.
   * - ``ZoomContainerInDetail``
     - A zooming diagram uses the zoomed element itself.
   * - ``ZoomWindowNotClosed``
     - A synchronous zoomed call is not closed.
   * - ``SameLevelAsyncWindowOverlap``
     - A second call into the receiver occurs before ``score-window-end``.
   * - ``SameLevelAsyncWindowEndInvalid``
     - A ``score-window-end`` ends no asynchronous call or names more than one
       receiver.
   * - ``InteractionRefInvalid``
     - The ``arch-ref`` box is malformed.
   * - ``InteractionRefTargetMissing`` / ``InteractionRefTargetAmbiguous``
     - The named diagram does not exist or exists more than once.
   * - ``InteractionRefParticipantOutsideBoundary``
     - The referenced diagram uses an element outside the participants of
       ``ref over``.
   * - ``InteractionRefCycle``
     - The referenced diagram leads back to the referring diagram.
   * - ``InteractionRefCaseUncovered``
     - One case of an ``alt`` has an ``arch-ref``, another case with calls has
       none.

See the :doc:`sequence refinement validator <../../../development/validator_specs/sequence_refinement>`
and the :doc:`findings index <../../../reference/findings>`.

Rule reference
--------------

- :bzl:obj:`architectural_design`
