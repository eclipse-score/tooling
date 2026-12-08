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

Dependability Analysis
======================

A SEooC has to do what its requirements say, and nothing dangerous besides.
The dependability analysis checks this with three questions: how can the
element fail, why would it, and what stops it? It starts where the SEooC meets
the system, the public API of the :doc:`architectural_design`, and works
inwards through the architecture and the :doc:`unit_design`. What it finds
comes back as identified measures: component requirements, assumptions of use
or assumed system requirements.

Dependability covers safety and security. Only the safety analysis is
implemented so far, so this guide is about safety. The
``dependability_analysis`` rule bundles the analyses of a dependable element:
it evaluates the ``safety_analysis`` input, while ``security_analysis`` and
``dfa`` are placeholders whose files are only staged into the documentation. A
complete working example is the
`SEooC example <https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score/examples/seooc/safety_analysis>`_.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      The element must work as specified. The analysis shows whether it can
      still introduce safety-critical behaviour into the system, and records
      why it cannot.

   .. grid-item-card:: :octicon:`tools;1em` How

      Find failure modes at the public API, trace each one down to its root
      causes with a fault tree, assess every root cause and wire the artifacts
      in Bazel.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A traced chain from public API method to failure mode, root cause and
      measure. ``bazel test`` fails on a broken or missing link.

This page explains the concepts. Each topic has its own subpage, listed under
:ref:`dependability-workflow`.

.. _dependability-concepts:

Concepts
--------

.. _dependability-methods:

The analysis in three steps
~~~~~~~~~~~~~~~~~~~~~~~~~~~

Three methods, one after the other. Each picks up where the previous one
stops and hands its result on.

.. steps::

   .. step:: System FMEA: what can go wrong?

      From the system's point of view a SEooC is a leaf of the system FMEA.
      Apply guidewords such as *too late* or *corrupted* to its intended
      behaviour, as described by its requirements, and ask what could go
      wrong. Every answer is a *failure mode*, stated where the SEooC meets
      the system: at the public API.

      Inductive and bottom-up at system level: how can the interface fail,
      and with what effect? Result: ``FailureMode`` records.
      → :doc:`dependability_analysis/failure_modes`

   .. step:: FTA inside the SEooC: why does it happen?

      A fault tree starts at one failure mode and works inwards. It looks for
      failures that can arise from the interaction of the units in the
      architectural design. Everything outside the SEooC is assumed to work as
      specified: the assumed system (working ECC RAM, to name one example) and
      the connected components. The tree therefore stops at the system
      boundary, just as the FMEA did.

      Deductive and top-down: which causes, alone or combined, produce the
      failure mode? Result: PlantUML fault trees and the generated
      ``RootCause`` records.
      → :doc:`dependability_analysis/fault_trees`

   .. step:: Root cause assessment: what stops it?

      For every root cause, explain how the measures work together to prevent
      it, or why it cannot occur at all. The measures are component
      requirements (the SEooC closes the cause itself), assumptions of use
      (the integrator closes it) or assumed system requirements (the assumed
      system already guarantees it). Result: ``RootCauseAssessment`` records.
      → :doc:`dependability_analysis/root_cause_assessment`

Each step reads a different part of the design. :doc:`dependability_analysis/design_inputs`
shows where to look and where the measures land.

The rules verify that records are linked and traced; they cannot tell whether
the analysis is complete or correct. Identifying failure modes, reasoning
about causes and choosing measures remains a safety-engineering activity.

.. _dependability-artifacts:

Artifacts and traceability
~~~~~~~~~~~~~~~~~~~~~~~~~~

The ``failure_modes`` and ``safety_analysis`` targets bundle
four linked artifacts:

.. list-table::
   :header-rows: 1
   :widths: 20 20 40 20

   * - Artifact
     - Format
     - What it represents
     - Origin
   * - Public API
     - PlantUML (``architectural_design.public_api``)
     - Interfaces where failures manifest; one ``ApiMethod`` record per method
     - Generated
   * - Failure modes
     - TRLC
     - FMEA effects: what can go wrong and its impact
     - Authored
   * - Fault trees
     - PlantUML
     - Decomposition of each failure mode into root causes
     - Authored; ``RootCause`` records generated
   * - Root cause assessments
     - TRLC
     - Per root cause: the measures that address it, or why it does not apply
     - Authored

The links between them:

- ``FailureMode.interface`` references the ``ApiMethod`` records generated from
  the ``public_api`` diagrams.
- A ``$FailureMode`` node in a fault tree names the fully qualified TRLC record
  names (``Package.RecordName``) of the failure modes it covers.
- A ``$RootCause`` alias becomes a generated ``RootCause`` record that lists
  the failure modes of every tree it is part of. A ``RootCauseAssessment``
  references it from ``root_causes`` and lists its measures in ``measures``;
  the measures never reference a root cause.

Arrows point from the referencing record to the referenced one:

.. uml:: ../_assets/safety_analysis_linkage.puml
   :align: center
   :alt: Record linkage of the safety analysis
   :width: 100%

.. _dependability-checks:

Checks
~~~~~~

``bazel test`` of the ``safety_analysis`` checks the diagrams and TRLC
consistency. The ``dependability_analysis`` checks the chain from the
public API down to the root causes; the traceability report of the enclosing
``dependable_element`` checks the assessments. Both are described in
:doc:`dependability_analysis/checks`; the complete list is in
:doc:`../reference/checks`.

.. _dependability-workflow:

Workflow
--------

.. steps::

   .. step:: Take the design as input

      Find the entry points, the places where causes hide and where measures
      land.
      → :doc:`dependability_analysis/design_inputs`

   .. step:: Identify the failure modes

      Apply the fault models to each public API method.
      → :doc:`dependability_analysis/failure_modes`

   .. step:: Analyze the causes

      Decompose each failure mode into root causes with a fault tree.
      → :doc:`dependability_analysis/fault_trees`

   .. step:: Assess every root cause

      Argue with a ``CompReq``, an ``AoU``, an ``AssumedSystemReq`` or a
      rationale why it is addressed.
      → :doc:`dependability_analysis/root_cause_assessment`

   .. step:: Wire the targets

      Bundle the artifacts in Bazel and attach them to the dependable element.
      → :doc:`dependability_analysis/wiring`

   .. step:: Read the checks

      Know what ``bazel test`` verifies and how to fix a finding.
      → :doc:`dependability_analysis/checks`

.. toctree::
   :hidden:
   :maxdepth: 1

   dependability_analysis/design_inputs
   dependability_analysis/failure_modes
   dependability_analysis/fault_trees
   dependability_analysis/root_cause_assessment
   dependability_analysis/wiring
   dependability_analysis/checks

Rule reference
--------------

- :bzl:obj:`failure_modes`
- :bzl:obj:`fault_trees` (deprecated, removal in 4.0.0; use
  ``safety_analysis(srcs, fta_package)``)
- :bzl:obj:`safety_analysis`
- :bzl:obj:`dependability_analysis`
- :bzl:obj:`dependable_element`
