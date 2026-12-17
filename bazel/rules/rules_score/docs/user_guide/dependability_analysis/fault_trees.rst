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

A failure mode tells you *what* goes wrong; a fault tree tells you *why*. Start
at the failure mode and keep asking what could cause it, and what could cause
that, until every leaf is something you can put a measure on.

The tree looks inside the SEooC. It covers failures that arise from the
interaction of the units in the architectural design; the static design, the
sequences and the unit design tell where to look, see :doc:`design_inputs`.
Everything outside is taken as given: the assumed system (working ECC RAM, for
example) and the connected components behave as specified, so the tree stops at
the system boundary.

Two kinds of gate combine the causes:

- An **OR gate** says any single child cause is enough to produce the parent.
  It is the default for independent causes.
- An **AND gate** says all children must occur together, such as a fault plus
  the failure of a safety mechanism. Only an AND gate justifies a lower
  residual risk, so use it only when the combination is real.

Stop decomposing at an actionable root cause, not at a vague restatement of the
failure. "Memory corrupted" is a restatement; "unit A writes past the end of
its buffer" is a cause you can place a measure on.

See :doc:`../dependability_analysis` for the overall workflow and
:doc:`root_cause_assessment` for assessing each leaf.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A failure mode is only actionable once its root causes are known. A tree
      shows which causes, alone or combined, produce it.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw one PlantUML tree per failure mode with the SCORE FTA procedures
      and list the files in ``safety_analysis.srcs`` (distinct file names).

   .. grid-item-card:: :octicon:`verified;1em` Result

      Generated ``RootCause`` records linked to their failure modes, ready to
      be assessed. ``bazel test`` checks every link down to the root causes.
      The docs page embeds each diagram with ``.. uml:: <name>``, drawn with its links
      by a build action. A rejected diagram fails the docs build; at ``development``
      maturity PlantUML's error SVG is embedded and the finding is in the ``sarif``
      output group. A diagram that only Sphinx can draw (``<img>``, ``%date``, several
      ``@startuml``) is drawn there from its source, without links.

A SCORE language on top of PlantUML
-----------------------------------

PlantUML has no fault-tree notation, so SCORE added one: a small language made
of PlantUML procedures (macros), defined in
`fta_metamodel.puml <https://github.com/eclipse-score/tooling/blob/main/plantuml/fta_metamodel.puml>`_.
You do not draw boxes and arrows. You call one procedure per node and name its
parent, and the same calls do two jobs: PlantUML renders them as the diagram,
and the ``puml_cli`` parser reads them to check the tree and to generate the
root cause records. Plain PlantUML shapes mean nothing to the analysis.

.. note::

   Start every FTA diagram with ``!include fta_metamodel.puml``. The Sphinx
   build finds the file by itself. For a live preview, the editor needs the
   folder too. With the VS Code PlantUML extension, add it to
   ``.vscode/settings.json``, relative to the workspace root:

   .. code-block:: json

      {
        "plantuml.includepaths": ["bazel-<workspace>/external/score_tooling+/plantuml"]
      }

   Replace ``<workspace>`` with the name of your workspace folder; inside the
   ``score_tooling`` repository itself the folder is ``plantuml``. Build once
   first so that Bazel has fetched the module.

Each tree gets its own diagram. This is the tree of
``SampleLibrary.SampleFailureMode``:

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

Read it from the top. ``JustBadLuck`` and ``ShmemCreatedWrongName`` each suffice
to cause the failure mode (OR gate). The intermediate event needs
``NoMoreCookies`` and ``NoMoreCoffee`` together (AND gate). Every root cause,
the ovals, needs an assessment (:doc:`root_cause_assessment`).

The vocabulary
~~~~~~~~~~~~~~

Six procedures make up the language. Every node except the ``$FailureMode``
names its parent in ``connection``:

.. list-table::
   :header-rows: 1
   :widths: 34 12 54

   * - Procedure
     - Shape
     - Meaning
   * - ``$FailureMode(name, fm1, ..., fm8)``
     - Box
     - The root of the tree. Each ``fm*`` is the fully qualified TRLC name
       (``Package.RecordName``) of a ``FailureMode`` record the tree covers;
       ``fm1`` is required, up to eight in total. ``fm1`` doubles as the
       node's alias: the gates below connect to it.
   * - ``$OrGate(alias, connection)``
     - OR gate
     - Any single child is sufficient for the parent to occur.
   * - ``$AndGate(alias, connection)``
     - AND gate
     - All children must occur for the parent to occur.
   * - ``$IntermediateEvent(name, alias, connection)``
     - Box
     - A cause that is not yet a root cause and is decomposed further by a
       gate below it.
   * - ``$RootCause(name, alias, connection)``
     - Oval
     - A leaf. ``name`` is the label, ``alias`` a plain TRLC identifier that
       becomes the record name of a generated ``RootCause`` which an
       assessment references.
   * - ``$TransferInGate(alias, connection)``
     - Triangle
     - Reuse a whole failure-mode tree.
   * - ``$TransferInGate(name, target, alias, connection)``
     - Upward triangle with label
     - Reuse a whole tree, an intermediate event, or a partial tree; see
       :ref:`fta-transfer-in`.
   * - ``$TransferOutEvent(name, alias)``
     - Downward triangle with label
     - Root of a reusable partial tree. It has no parent or failure mode of
       its own.

Declare the tree from the top down:

1. The ``$FailureMode`` first. It is the root and has no ``connection``.
2. The gates, with ``connection`` set to the ``$FailureMode`` alias (``fm1``).
3. The ``$IntermediateEvent`` and ``$RootCause`` nodes, with ``connection`` set
   to the enclosing gate's alias.

.. code-block:: text

   $FailureMode                      <- root, no connection
       +-- $OrGate(alias="OG_1", connection="FailureMode.fm1")
               +-- $RootCause(alias="RootCauseA", connection="OG_1")
               +-- $RootCause(alias="RootCauseB", connection="OG_1")

Only the ``$FailureMode`` and ``$RootCause`` aliases refer to TRLC records.
Gate and intermediate-event aliases (e.g. ``OG_1``) are local identifiers of the
diagram.

.. _fta-failure-mode-links:

Several failure modes in one tree
---------------------------------

Pass every failure mode a tree covers as ``$FailureMode`` arguments. Related
failure modes then share one tree instead of duplicating it:

.. code-block:: text

   $FailureMode("Message lost, incomplete, or corrupted during transmission",
             "MessagePassing.MessageLost",
             "MessagePassing.MessagePartiallyDelivered",
             "MessagePassing.MessageCorrupted")

A failure mode can therefore have several trees (a tree reused by transfer, or a
root cause drawn in several diagrams) and a tree can serve several failure
modes. The generated page links each failure mode to the diagrams that cover it,
and shows each diagram once in its *Fault Trees* section, listing the failure
modes it covers.

In the diagram, a tree with one failure mode draws it as the box. A tree with
several draws the box with the ``name`` and one note per failure mode beside it,
each carrying its fully qualified name.

Clickable diagrams
------------------

On the generated page the diagrams are clickable. The failure mode (box or
note) jumps to its section, a root cause (oval) to its card, and a transfer
gate to the failure mode it transfers into. A root cause drawn under several
failure modes opens the card of the first failure mode of its tree. Each link
carries a tooltip. The page learns what a diagram draws from
``fault_trees.json``, which ``puml_cli`` writes next to ``fta_events.trlc``; the
authored diagram is not changed.

Generated root causes
---------------------

You never write a root cause record by hand. The ``puml_cli`` FTA parser reads
every ``$FailureMode`` and ``$RootCause`` of the ``safety_analysis`` ``srcs``
and generates a TRLC package, named by the ``fta_package`` attribute (default: a
name derived from the ``safety_analysis`` target; set it explicitly to reference
the package from assessments), with one
``RootCause`` record per reachable ``$RootCause`` alias. Its ``failure_modes``
field lists the failure modes of the ``$FailureMode`` root it hangs under. All
that is left for you is to import the package and reference its records from
the assessments, see :doc:`root_cause_assessment`.

A ``$RootCause`` alias reused in several diagrams of one ``safety_analysis``
yields one record whose ``failure_modes`` are the union of all its trees. All
uses must have the same title, otherwise the build fails.

.. _fta-transfer-in:

Transferring root causes
------------------------

``$TransferInGate(alias, connection)`` reuses a fault tree instead of copying
it. The root causes of the tree whose ``$FailureMode`` covers ``alias``, and of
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

Use ``$TransferInGate(name, target, alias, connection)`` to select a branch or
to give a transfer its own shape. ``name`` must match the destination label.
``alias`` is a plain identifier unique in the source diagram, independent of
``target``. The destination can be:

- ``Package.RecordName``: the whole fault tree covering that failure mode.
- ``Package.RecordName.EventAlias``: only the intermediate event with that
  alias below the named failure mode. Its sibling branches do not transfer.
- ``SharedAlias``: the partial tree whose ``$TransferOutEvent`` has that alias.
  A transfer-out alias must be unique across all diagrams of the analysis.
  Intermediate events inside a partial tree cannot be targeted; transfer the
  whole partial tree.

.. code-block:: text

   ' message_lost_fta.puml, replace the whole-tree transfer below OG1
   $TransferInGate("Overload", "MessagePassing.ChannelBroken.Overload", "OverloadIn", "OG1")
   $TransferInGate("Shared clock", "SharedClock", "ClockIn", "OG1")

   ' channel_broken_fta.puml, below the ChannelBroken failure mode
   $OrGate("ChannelGate", "MessagePassing.ChannelBroken")
   $IntermediateEvent("Overload", "Overload", "ChannelGate")
   $RootCause("Queue full", "QueueFull", "Overload")
   $RootCause("Cable disconnected", "CableDisconnected", "ChannelGate")

   ' shared_clock_fta.puml
   $TransferOutEvent("Shared clock", "SharedClock")
   $OrGate("ClockGate", "SharedClock")
   $RootCause("Clock stalled", "ClockStalled", "ClockGate")

``MessageLost`` inherits ``QueueFull`` and ``ClockStalled``, but not
``CableDisconnected``. The root-cause cards show the transfer gates and their
source lines. Share one root-cause identity only when the same argument and
measures apply to every inheriting failure mode.

Both forms require a unique destination in the same ``safety_analysis`` and
reject cycles, including cycles across diagrams. A root cause or transfer gate
must connect to a failure mode or a transfer-out root. The diagram check also
reports every standalone partial tree that no failure mode reaches; the build
only warns. A transfer into an intermediate event of its own tree is
redundant, since the tree already draws it, and is warned about.

The macro parameters of ``$TransferInGate`` are ``$name, $target, $alias,
$connection``; calls with two arguments are unchanged.

The two-argument form remains supported. Its first argument doubles as the
PlantUML shape name, so several calls to the same destination share one shape,
and cannot use a destination whose first failure-mode alias is already a node
of the same diagram. The four-argument form avoids these shape collisions.

For complete examples and the BUILD wiring, see :doc:`wiring` and the
`SEooC safety-analysis example <https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score/examples/seooc/safety_analysis>`_.

.. seealso::

   :bzl:obj:`safety_analysis`
