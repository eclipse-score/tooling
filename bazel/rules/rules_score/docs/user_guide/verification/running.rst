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

Running the Verification
========================

Not every ``bazel build`` or ``bazel test`` runs every check. This page shows
what runs where: the verdicts of the parts, the unit and component tests, and
the traceability test of the dependable element.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A green build does not mean that everything is verified. Verdicts and
      tests are test targets and only run when you test them.

   .. grid-item-card:: :octicon:`tools;1em` How

      Run ``bazel test`` on the unit labels, the test labels and the
      ``dependable_element`` before a release.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Findings fail in ``release`` maturity and are warnings in
      ``development``.

What runs where
---------------

.. list-table::
   :header-rows: 1
   :widths: 26 20 54

   * - Verification
     - Run with
     - Effect
   * - Architectural design verdict
     - ``bazel test //pkg:<architectural_design>``
     - Checks the diagrams against each other, see :doc:`../../reference/checks`.
       With ``public_api`` it also runs ``trlc --verify`` on the generated
       ``public_api.trlc``.
   * - Unit verdict
     - ``bazel test //pkg:<unit>``
     - Checks the unit design against the implementation, see
       :ref:`unit-design-modeled-implemented`.
   * - Component verdict
     - ``bazel test //pkg:<component>``
     - Enforces the traceability of the component and its nested components, see
       :ref:`part-traceability`.
   * - Safety analysis verdict
     - ``bazel test //pkg:<safety_analysis>``
     - Checks the fault trees and records and traces the public API down to the
       assessments, see :doc:`../dependability_analysis/checks`.
   * - Requirements checks
     - ``bazel test //pkg:<requirements>``
     - Runs TRLC and the version-pin check per requirements target, see
       :doc:`../requirements/checks`.
   * - Unit and component tests
     - ``bazel test //pkg:<test>``
     - Run with native ``bazel test`` semantics.
   * - Test evidence
     - ``bazel build``
     - The test executables run as build actions to collect gtest XML for the
       traceability report. This is not a test run.
   * - Test case coverage lock
     - ``bazel build``, ``bazel test //pkg:<dependable_element>``
     - Compares the coverage with the committed lock, see
       :doc:`test_case_coverage`.
   * - Dependable element verdict
     - ``bazel test //pkg:<dependable_element>``
     - Validates the architecture against the Bazel tree, runs the TRLC version
       pin and ASIL coverage checks (:doc:`../requirements/checks`) and
       enforces the traceability rules on the
       pre-built report, see :doc:`traceability`.

Unit and architectural design verdicts run with fixed arguments. ``maturity``
comes from the target; ``--test_arg`` and ``--test_env`` change nothing. Set the
log level with ``--//bazel/rules/rules_score:verbosity=debug``.

Unit verdict
------------

Each ``unit`` target is also a test target. ``bazel test //pkg:<unit>`` checks
the consistency between the unit design and the implementation FlatBuffers.
Findings fail in ``release`` maturity and are reported as warnings in
``development`` maturity.

Builds that consume unit evidence (for example component or documentation
builds) still produce gtest XML for traceability; they do not run this verdict.
Building or testing a ``dependable_element`` does not run the verdicts of its
units, but a ``release`` element rejects ``development`` units. Run
``bazel test //...`` (or the unit labels) before release.

Tests
-----

The ``tests`` of a unit remain separate Bazel test targets. They run as
build-phase evidence to produce gtest XML; run the test labels directly to
execute them with native ``bazel test`` semantics.

Component tests also run as build actions and appear as integration-test
evidence. A component test target without an executable, for example a
filegroup, fails the build in ``release`` maturity and is skipped with a warning
in ``development``.

The ``dependable_element.tests`` attribute does not execute or trace additional
tests.

Dependable element test
-----------------------

``bazel test //pkg:<dependable_element>`` validates the static design against
the Bazel component and unit tree, runs the TRLC version-pin and ASIL-coverage
checks (see :doc:`../requirements/checks`), checks safety metadata, and runs
``lobster-ci-report`` on the report that the build assembled. It fails on
findings in ``release`` maturity; ``development`` reports them as warnings, see
:doc:`traceability`.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` The unit labels were tested,
  not only built.
- :octicon:`check-circle-fill;1em;sd-text-success` The requirements labels were
  tested.
- :octicon:`check-circle-fill;1em;sd-text-success` The test labels were tested
  with ``bazel test``.
- :octicon:`check-circle-fill;1em;sd-text-success` The ``dependable_element`` was
  tested.
- :octicon:`check-circle-fill;1em;sd-text-success` ``maturity`` is ``release``
  for a release.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Unit verdict
     - The design does not match the implementation, see
       :doc:`../unit_design/modeling`.
   * - Unit maturity
     - A ``release`` element contains a ``development`` unit.
   * - Component test
     - A component test target has no executable (``release``).

Rule reference
--------------

- :bzl:obj:`unit`
- :bzl:obj:`component`
- :bzl:obj:`dependable_element`
