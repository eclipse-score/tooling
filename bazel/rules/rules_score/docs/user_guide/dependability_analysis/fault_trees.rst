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

Fault Trees
===========

Use an FTA to decompose a failure mode into actionable root causes. Describe
the effect first (:doc:`failure_modes`), then build the tree top-down from the
failure mode to its root causes. The architecture, sequences and unit design
tell where to look, see :doc:`design_inputs`:

- Use an **OR gate** when any single child cause is sufficient to produce the
  parent; this is the default for independent causes.
- Use an **AND gate** only when all children must occur together, such as a
  fault plus the failure of a safety mechanism; this is what justifies a lower
  residual risk.
- Decompose until every leaf is an actionable root cause you can place a
  measure on, not a vague restatement of the failure.

See :doc:`../dependability_analysis` for the overall workflow and
:doc:`root_cause_assessment` for assessing each leaf.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A failure mode is only actionable once its root causes are known. A tree
      shows which causes alone or in combination produce it.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw one PlantUML tree per failure mode with the FTA metamodel and list
      the files in a ``fault_trees`` target.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Generated ``RootCause`` records linked to their failure modes, ready to
      be assessed. ``bazel test`` checks every link down to the root causes.

Model the tree in PlantUML
--------------------------

Each failure mode gets its own diagram. The
`FTA metamodel <https://github.com/eclipse-score/tooling/blob/main/plantuml/fta_metamodel.puml>`_
(``plantuml/fta_metamodel.puml``) provides the graphical elements as
procedures; no standard PlantUML shapes are needed. Every FTA ``.puml`` file
must begin with ``!include fta_metamodel.puml``.

The tree of ``SampleLibrary.SampleFailureMode``:

.. tab-set::
   :sync-group: diagram

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../examples/seooc/safety_analysis/sample_fta.puml
         :align: center
         :alt: Example FTA diagram

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../examples/seooc/safety_analysis/sample_fta.puml
         :language: text
         :start-at: !include

``JustBadLuck`` and ``ShmemCreatedWrongName`` alone are sufficient to cause the
failure mode (OR gate), while ``NoMoreCookies`` and ``NoMoreCoffee`` must occur
together (AND gate) to cause the intermediate event. Each root cause needs an
assessment (:doc:`root_cause_assessment`).

Each element points to its parent through ``connection``:

.. list-table::
   :header-rows: 1

   * - Procedure
     - Purpose
   * - ``$FailureMode(name, fm1, ..., fm8)``
     - Root node. Each ``fm*`` is the fully qualified TRLC name
       (``Package.RecordName``) of a ``FailureMode`` record the node covers;
       ``fm1`` is required, up to eight in total. ``fm1`` doubles as the
       node's alias, the connection point of its gates.
   * - ``$OrGate(alias, connection)``
     - Any single child is sufficient for the parent to occur.
   * - ``$AndGate(alias, connection)``
     - All children must occur for the parent to occur.
   * - ``$IntermediateEvent(name, alias, connection)``
     - Intermediate cause, decomposed further by gates.
   * - ``$RootCause(name, alias, connection)``
     - Leaf. ``alias`` is a plain TRLC identifier; it becomes the record name
       of a generated ``RootCause`` that an assessment references.
   * - ``$TransferInGate(alias, connection)``
     - The root causes of another tree count as causes of this tree; see
       :ref:`fta-transfer-in`.

``connection`` is the alias of the parent node. Declare the tree from the top
down:

1. The ``$FailureMode`` first; it is the root and has no ``connection``.
2. The gates, with ``connection`` set to the ``$FailureMode`` alias (``fm1``).
3. The ``$IntermediateEvent`` and ``$RootCause`` nodes, with ``connection`` set
   to the enclosing gate's alias.

.. code-block:: text

   $FailureMode                      <- root, no connection
       +-- $OrGate(alias="OG_1", connection="FailureMode.fm1")
               +-- $RootCause(alias="RootCauseA", connection="OG_1")
               +-- $RootCause(alias="RootCauseB", connection="OG_1")

Gate and intermediate-event aliases (e.g. ``OG_1``) are local identifiers of
the diagram; they do not refer to TRLC records.

.. _fta-failure-mode-links:

Several failure modes in one tree
---------------------------------

Pass every failure mode a node covers directly as ``$FailureMode`` arguments.
Related failure modes then share one tree instead of duplicating it:

.. code-block:: text

   $FailureMode("Message lost, incomplete, or corrupted during transmission",
             "MessagePassing.MessageLost",
             "MessagePassing.MessagePartiallyDelivered",
             "MessagePassing.MessageCorrupted")

Generated root causes
---------------------

A Rust tool (the ``puml_cli`` FTA parser) reads every ``$FailureMode`` and
``$RootCause`` of the ``fault_trees`` ``srcs`` and generates a TRLC package
(``fta_events.trlc``, imported as ``<fta_package>``) with one ``RootCause``
record per reachable ``$RootCause`` alias. Its ``failure_modes`` field lists
the failure modes of the ``$FailureMode`` root it hangs under. No manual
linking is needed beyond importing that package and referencing its records
from the assessments; see :doc:`root_cause_assessment`.

.. _fta-transfer-in:

Transferring root causes
------------------------

``$TransferInGate(alias, connection)`` reuses a fault tree instead of copying
it: the root causes of the tree whose ``$FailureMode`` covers ``alias``, and of
every tree that tree transfers into in turn, become root causes of the
transferring tree.

.. code-block:: text

   ' message_lost_fta.puml
   $FailureMode("Message lost", "MessagePassing.MessageLost")
   $OrGate("OG1", "MessagePassing.MessageLost")
   $TransferInGate("MessagePassing.ChannelBroken", "OG1")

   ' channel_broken_fta.puml
   $FailureMode("Channel broken", "MessagePassing.ChannelBroken")
   ...

An inherited root cause is generated and assessed once, keeps the diagram and
line of its own ``$RootCause`` call, and lists the failure modes of every tree
it is part of. The ASIL of its assessment must be at least that of the highest
of these failure modes, so adding a transfer can make an existing assessment
fail the ASIL check.

Limitations:

- Only ``alias`` identifies the target; there is no separate label. The
  triangle is drawn without text; with ``clickable_plantuml`` it links to the
  diagram that defines the target.
- ``alias`` must be a failure-mode name (``Package.RecordName``); free labels
  such as ``Transfer1`` fail the build.
- The target tree must be in a diagram of the same ``fault_trees`` target (the
  same diagram or another one of its ``srcs``). Transfers into another
  ``fault_trees`` target are not possible.
- A target that no ``$FailureMode`` covers, that several ``$FailureMode`` calls
  cover, or that leads back to the transferring tree (also through other
  trees) fails the build.
- ``alias`` is also the PlantUML name of the triangle, so several gates of one
  diagram naming the same target share one triangle linked to each of their
  parents.
- For the same reason, a gate cannot name the first failure mode (``fm1``) of a
  ``$FailureMode`` of its own diagram; the build fails. Name another failure
  mode (``fm2`` .. ``fm8``) of that tree or move the tree into its own diagram.
- A gate whose ``connection`` does not lead to a ``$FailureMode`` is ignored
  with a warning.

For complete examples and the BUILD wiring, see :doc:`wiring` and the
`SEooC safety-analysis example <https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score/examples/seooc/safety_analysis>`_.

.. seealso::

   :bzl:obj:`fault_trees`
