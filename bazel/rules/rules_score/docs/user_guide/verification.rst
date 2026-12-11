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

Verification
============

Verification shows that the implementation, the tests and the analyses back the
design and the requirements. The evidence is a set of tests and analyses that
you attach to the ``unit``, ``component`` and ``dependable_element`` targets.
The build collects evidence and generates reports; verdict tests check that
requirements and design elements are traced to it.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Evidence is only credible if every requirement is traced to design and
      tests, and every design element to its implementation.

   .. grid-item-card:: :octicon:`tools;1em` How

      Write annotated tests, attach them to the targets, state the coverage in
      a lock file and run ``bazel test`` on the units and the dependable
      element.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A traceability report and a failing test on any broken link. Findings
      fail in ``release`` maturity and warn in ``development``.

This page explains the concepts. Each topic has its own subpage, listed under
:ref:`verification-workflow`.

.. _verification-concepts:

Concepts
--------

.. _verification-two-ways:

Two ways of verifying
~~~~~~~~~~~~~~~~~~~~~

``rules_score`` verifies on two levels. Each has its own test target.

.. list-table::
   :header-rows: 1
   :widths: 18 22 30 30

   * - Verification
     - Target
     - Question
     - Result
   * - Unit verdict
     - ``unit``
     - Does the code implement the unit design?
     - Pass or fail of ``bazel test //pkg:<unit>``.
   * - Traceability
     - ``dependable_element``
     - Is every requirement linked to design, tests and analysis, and every
       test to a requirement?
     - Pass or fail of ``bazel test //pkg:<dependable_element>`` and a
       traceability report.

The unit verdict is described in :doc:`unit_design/modeling`, how both run in
:doc:`verification/running`.

.. _verification-evidence:

Evidence
~~~~~~~~

Evidence is what the traceability report links to the requirements. You attach
it to the targets of the architecture, see :ref:`architecture-hierarchy`.

.. list-table::
   :header-rows: 1
   :widths: 24 24 52

   * - Evidence
     - Attribute
     - Meaning
   * - Unit tests
     - ``unit.tests``
     - GoogleTest ``cc_test`` targets. Each test case carries a
       ``lobster-tracing`` annotation, see :doc:`verification/writing_tests`.
   * - Test specifications
     - ``unit.test_specs``
     - Semi-formal RST specifications for scenarios that Given/When/Then does not
       fit, see :doc:`verification/test_specifications`.
   * - Component tests
     - ``component.tests``
     - Integration tests of a component, traced like unit tests.
   * - Test case coverage lock
     - ``component.test_case_coverage_lock``
     - The committed claim that the test cases cover the component
       requirements completely, see :doc:`verification/test_case_coverage`.
   * - Manual analysis
     - ``dependable_element.manual_analysis``
     - A reviewed analysis that handles a received assumption of use, see
       :ref:`aou-handle-manual`.

``dependable_element.tests`` neither runs nor traces tests; attach tests to the
unit or the component that they verify.

.. _verification-traceability-model:

Traceability
~~~~~~~~~~~~

The report connects requirements, design, tests and safety analysis. The
``dependable_element`` test enforces its rules against that report and fails on
a broken link. The links and the report are described in
:doc:`verification/traceability`.

.. _verification-checks:

Checks
~~~~~~

Each subpage ends with the checks of its topic; the complete list is in
:doc:`../reference/checks`, the effect of ``maturity`` in
:doc:`maturity_and_findings`.

.. _verification-workflow:

Workflow
--------

.. steps::

   .. step:: Write the tests

      Write GoogleTest cases and annotate them with the requirements that they
      cover.
      → :doc:`verification/writing_tests`

   .. step:: Specify complex tests

      Describe multi-step scenarios as semi-formal RST test specifications.
      → :doc:`verification/test_specifications`

   .. step:: State the coverage

      Commit the lock file that claims the coverage of the component
      requirements.
      → :doc:`verification/test_case_coverage`

   .. step:: Run the verification

      Run the unit verdicts, the tests and the dependable element test.
      → :doc:`verification/running`

   .. step:: Read the traceability

      Follow the links from requirements to evidence and fix broken ones.
      → :doc:`verification/traceability`

.. toctree::
   :hidden:
   :maxdepth: 1

   verification/writing_tests
   verification/test_specifications
   verification/test_case_coverage
   verification/running
   verification/traceability

Rule reference
--------------

- :bzl:obj:`unit`
- :bzl:obj:`component`
- :bzl:obj:`dependable_element`
- :bzl:obj:`test_specification`
