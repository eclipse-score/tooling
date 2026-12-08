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

The dependability analysis asks how the SEooC can fail, why, and what prevents
it. It is anchored in the design: the failures start at the public API of the
:doc:`architectural_design`, the causes are found in the architecture and the
:doc:`unit_design`, and the measures return into the design as component
requirements or as assumptions of use.

The ``dependability_analysis`` rule bundles the analyses of a dependable
element. Only the ``safety_analysis`` input is implemented; ``security_analysis``
and ``dfa`` are placeholders that are accepted but not evaluated. This guide
covers the safety analysis. A complete working example is the
`SEooC example <https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score/examples/seooc/safety_analysis>`_.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A SEooC is a leaf of the system FMEA. Its failure modes, their root
      causes and the measures against them must be analysed and traceable.

   .. grid-item-card:: :octicon:`tools;1em` How

      Identify failure modes per public API method, decompose them into root
      causes with fault trees, assess every root cause and wire the artifacts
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

Methods and work products
~~~~~~~~~~~~~~~~~~~~~~~~~

A safety analysis identifies failures that could violate a safety goal or
requirement, finds their root causes and derives measures. Three methods are
chained; each has its own work product:

.. list-table::
   :header-rows: 1
   :widths: 18 30 22 30

   * - Method
     - Question
     - Work product
     - Guide
   * - FMEA (*Failure Mode and Effects Analysis*)
     - Inductive, bottom-up: how can the interface fail and with what effect?
     - ``FailureMode`` records
     - :doc:`dependability_analysis/failure_modes`
   * - FTA (*Fault Tree Analysis*)
     - Deductive, top-down: which root causes, alone or combined, produce the
       failure mode?
     - PlantUML fault trees, generated ``RootCause`` records
     - :doc:`dependability_analysis/fault_trees`
   * - Root cause assessment
     - What addresses each root cause, or why can it not occur?
     - ``RootCauseAssessment`` records
     - :doc:`dependability_analysis/root_cause_assessment`

From the system's point of view a SEooC is a leaf of the system FMEA. Its
failure modes follow from applying the fault models to its interface, the
public API. The rules verify that records are linked and traced; they cannot
tell whether the analysis is complete or correct. Identifying failure modes,
reasoning about causes and choosing measures remains a safety-engineering
activity.

.. _dependability-design:

Analysis and design
~~~~~~~~~~~~~~~~~~~

Each step of the analysis uses a different part of the design:

.. list-table::
   :header-rows: 1
   :widths: 24 50 26

   * - Design element
     - Role in the analysis
     - Link
   * - Public API
     - Entry points: one generated ``ApiMethod`` per method, each referenced by
       a ``FailureMode``.
     - Enforced by the build
   * - Static and dynamic design, internal API
     - Where causes are looked for: the units and interfaces a call passes
       through and the sequences it follows.
     - Guidance
   * - Unit design
     - Ownership, state and collaboration inside a unit that can fail.
     - Guidance
   * - Component requirements
     - Measures of a root cause assessment; allocated to a component, verified
       by tests.
     - Enforced by the build
   * - Assumptions of use
     - Obligations for conditions the SEooC cannot guarantee itself.
     - Enforced by the build

:doc:`dependability_analysis/design_inputs` describes how to use each element.

.. _dependability-artifacts:

Artifacts and traceability
~~~~~~~~~~~~~~~~~~~~~~~~~~

The ``failure_modes``, ``fault_trees`` and ``safety_analysis`` targets bundle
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

``bazel test`` of the ``dependability_analysis`` checks the chain from the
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

      Argue with a ``CompReq``, an ``AoU`` or a rationale why it is addressed.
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
- :bzl:obj:`fault_trees`
- :bzl:obj:`safety_analysis`
- :bzl:obj:`dependability_analysis`
- :bzl:obj:`dependable_element`
