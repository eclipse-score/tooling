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

.. _automatic-validations:

Automatic Validations
=====================

Checks run at different moments, and a build does not run every test. The table
shows where each check executes; the sections below describe what it verifies.

.. list-table::
   :header-rows: 1
   :widths: 26 12 62

   * - Check
     - Trigger
     - Execution path
   * - Requirements validation (TRLC and model)
     - test
     - ``bazel test //pkg:<requirements_target>``. Building only the
       enclosing ``dependable_element`` does not run it.
   * - Requirement chain (version pins, ASIL coverage)
     - test
     - ``bazel test`` of the ``dependable_element`` runs ``trlc_check_runner``
       once over the requirements of all levels. The test fails on findings,
       or warns with ``maturity = "development"``.
   * - Architecture consistency (``architectural_design``)
     - test
     - ``bazel test //pkg:<architectural_design>`` runs the validation CLI over
       the views. ``release`` fails on findings; ``development`` warns.
       ``bazel build`` only parses the diagrams and fails on unparsable ones.
   * - Architecture consistency (``dependable_element``)
     - test
     - ``bazel test`` of the ``dependable_element`` checks the static design
       against the Bazel component/unit tree and the sequence refinement. The
       index assembly in ``bazel build`` only writes the inputs.
   * - Public API records
     - test
     - ``bazel test //pkg:<architectural_design>`` (with ``public_api``) also runs
       ``trlc --verify`` on the generated ``public_api.trlc``. TRLC errors fail in
       ``release`` and ``development``. The manual suite
       ``<architectural_design>_public_api_trlc_test`` is a deprecated alias,
       removed in 4.0.0.
   * - Unit design and implementation consistency
     - test
     - The ``unit`` target runs the validation CLI (:doc:`../user_guide/verification/running`).
   * - Certified scope
     - test
     - The dependable-element verdict checks transitive implementation
       dependencies against the declared certified scopes.
   * - Integrity level
     - test
     - The dependable-element verdict checks its direct dependable-element
       dependencies against the declared integrity level.
   * - Unit, component and architectural design maturity
     - test
     - The dependable-element verdict rejects a ``development`` unit, component,
       dependable-element dependency or ``architectural_design`` inside a
       ``release`` element, and warns in a ``development`` element.
   * - Test case coverage lock
     - build, test
     - A per-component build action runs when the component sets
       ``test_case_coverage_lock`` and compares the current gtest traceability
       view with the committed lock; it never fails the build. ``bazel test``
       of the component reports drift as an error, or as a warning at
       ``development`` maturity. ``bazel test`` of a ``dependable_element``
       does not report it.
   * - Traceability report generation
     - build
     - LOBSTER config, report and RST artifacts are generated whenever
       traceability inputs are present.
   * - Traceability enforcement
     - test
     - ``bazel test`` of the ``dependable_element`` runs ``lobster-ci-report``
       on the pre-built report.
   * - Component and safety analysis traceability
     - test
     - ``bazel test`` of a ``component`` or ``safety_analysis`` runs
       ``lobster-ci-report`` on its own part of the chain, see
       :ref:`part-traceability`.
   * - Unit and component test execution
     - build
     - The test executables run during the build to collect gtest XML that is
       converted into traceability evidence. This is not a test run; use
       ``bazel test`` on the test labels.

``maturity = "development"`` softens selected findings, not every error; see
:doc:`../user_guide/maturity_and_findings`.

Requirements
------------

For every ``assumed_system_requirements``, ``feature_requirements`` and
``component_requirements`` target, three layers of checks apply:

- **TRLC intrinsic checks**: syntax errors, wrong field types, missing
  mandatory fields, unknown fields, enum and array-cardinality violations, and
  broken cross-references.
- **S-CORE requirements model**: enforces the derivation chain
  ``AssumedSystemReq → FeatReq → CompReq``, requires an ``Asil`` safety
  classification and defines the safety-analysis vocabulary (``FailureMode``
  with HAZOP ``Guideword``\ s, ``RootCauseAssessment``, ``AoU``) used by
  ``dependability_analysis`` and ``assumptions_of_use``.
- **Requirement chain**: version pins and ASIL coverage over all levels of
  one element (:doc:`../user_guide/requirements`).

Architecture consistency
------------------------

The design layers are cross-checked against each other and against the actual
Bazel and C++ implementation:

.. uml:: ../_assets/seooc_architecture_validation.puml
   :align: center
   :width: 100%

- **Bazel ↔ static design**: every ``component``/``unit`` target must appear in
  the static PlantUML diagram and vice versa
  (:doc:`spec <../development/validator_specs/bazel_component>`).
- **Static design merge**: ``static`` may list more than one PlantUML file,
  e.g. a boundary overview plus detail diagrams. They are merged by entity id
  before the checks below run
  (:doc:`spec <../development/validator_specs/component_model>`).
- **Static ↔ public/internal API**: interfaces referenced in the static design
  must be declared by the public/internal API class diagrams
  (:doc:`public API spec <../development/validator_specs/component_public_api>`,
  :doc:`internal API spec <../development/validator_specs/component_internal_api>`).
- **Static ↔ dynamic design**: sequence-diagram participants and interface
  connections must match the units and interfaces of the static design
  (:doc:`spec <../development/validator_specs/component_sequence>`).
- **Dynamic ↔ internal API**: every sequence-diagram call must exist on the
  target interface, including cross-unit call roles; interface methods should
  be exercised somewhere
  (:doc:`spec <../development/validator_specs/sequence_internal_api>`).
- **Dynamic ↔ public API**: calls from an actor to the SEooC and callbacks to
  an actor must use public API interfaces and methods, or name a callback value
  registered by the actor (``<<callback>>`` interfaces)
  (:doc:`spec <../development/validator_specs/sequence_public_api>`). How to
  draw sequence diagrams: :doc:`guide <../user_guide/architecture/dynamic_design>`.
- **Design ↔ implementation**: unit design class diagrams (types, members,
  methods, enum literals, relationships) must match the generated C++
  implementation model
  (:doc:`spec <../development/validator_specs/class_design_implementation>`).
- **Public API ↔ failure modes**: every public API method (the ``ApiMethod``
  record generated from the public API class diagrams) must be referenced by a
  ``FailureMode`` via ``FailureMode.interface`` in the SEooC's own dependability
  analysis; unreferenced methods fail traceability
  (:doc:`../user_guide/dependability_analysis`).

Certified scope
---------------

Every Bazel target transitively reachable through ``unit.implementation`` must
fall inside the package tree declared by the element's own ``unit``/``component``
scope. Uncertified external dependencies are rejected, and the same scope may
not be declared twice (:doc:`spec <tools/scope_check>`).

.. uml:: ../_assets/scope_check.puml
   :align: center
   :width: 100%

Integrity level
---------------

A ``dependable_element`` must not depend (``deps``) on another with a lower
``integrity_level`` (order D > C > B > A > QM).

Test case coverage
------------------

A ``component`` can declare that its test cases completely cover its
requirements by committing a lock file with all test specifications and
requirement IDs. The build validates that neither the test specifications nor
the links changed (:doc:`spec <tools/test_case_coverage>`;
workflow in :doc:`../user_guide/verification/test_case_coverage`).

Traceability
------------

``bazel test`` runs ``lobster-ci-report`` over the merged requirement,
architecture, test and safety-analysis graph and fails if an item lacks full
up/down traceability. The levels and links are shown in
:doc:`../user_guide/verification/traceability`. Before the element is
assembled, two tests check their part of the chain with the ``maturity`` of the
target (``release`` fails, ``development`` warns):

- ``component``: every component requirement needs architecture and a unit or
  integration test, and every such test needs a component requirement.
- ``safety_analysis``: every public API method needs a failure mode, every
  failure mode a root cause and every root cause an assessment.

The ``dependability_analysis`` outputs no safety-analysis traceability report;
the ``safety_analysis`` test and the ``dependable_element`` test check it.
