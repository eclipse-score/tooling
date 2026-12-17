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

.. _safety-validation:

Checks
======

The rules verify that the chain from the public API to the root cause
assessments is complete. ``safety_analysis`` tests its diagrams, TRLC
consistency and its own chain from the public API to the assessments;
``dependable_element`` tests that chain across all analyses, plus own AoUs and
measures. The complete list of checks is in :doc:`../../reference/checks`.

.. code-block:: text

   ApiMethod (public_api.trlc) <- FailureMode.interface
                                      |
                                  $FailureMode
                                      |
                               AND / OR gate(s)
                                      |
                                  $RootCause <- RootCauseAssessment.root_causes
                                                       |
                                       CompReq / AoU / AssumedSystemReq

Safety analysis test
--------------------

``bazel test //safety_analysis:sample_safety_analysis`` in the SEooC example
runs the strict diagram check (``puml_cli --fta-check``), the TRLC consistency
checks and the traceability check. It fails if:

- a ``$FailureMode`` names no ``FailureMode`` record,
- a ``FailureMode`` of ``failure_modes`` has no ``interface``,
- an alias is defined twice, a root cause is dangling or a transfer target
  is not covered,
- a transfer gate alias is used twice in a diagram, or a ``$TransferOutEvent``
  partial tree is reached by no failure mode,
- a root cause references a failure mode outside ``failure_modes``,
- an assessment references an unknown root cause or a measure outside
  the ``AoU``, ``CompReq`` and ``AssumedSystemReq`` records of
  ``safety_measures``,
- several assessments list the same root cause,
- an assessment's ASIL is below its failure modes' or above its measures',
- a public API method has no failure mode,
- a failure mode has no root cause, or
- a root cause has no assessment.

The public API is that of the ``architectural_design`` targets in the ``deps`` of
``failure_modes``. Each analysis must cover all of it, also when several
analyses share a design. The report of this test leaves out the measures.

``maturity = "development"`` reports findings as warnings.

Dependable element traceability
-------------------------------

The traceability report of the enclosing ``dependable_element``
(:doc:`../verification`) checks the whole chain. ``bazel test`` of the
``dependable_element`` reports:

- an ``ApiMethod`` referenced by no ``FailureMode``,
- a ``FailureMode`` defined but covered by no ``$RootCause`` under a
  ``$FailureMode``,
- a ``$RootCause`` listed in no assessment's ``root_causes``, and an own
  ``AoU`` that no assessment lists (*missing reference to Root Cause
  Assessments*),
- a ``FailureMode`` referencing an ``ApiMethod`` of another architectural
  design (*unknown tracing target*), and stale measure version pins.

With the ``dependable_element``'s ``maturity = "release"`` (default) these fail
``bazel test``; ``development`` reports warnings. An element with a public API
needs a ``dependability_analysis`` with ``arch_design`` covering it. The
``dependability_analysis`` is no longer a test; its ``maturity`` is deprecated
and has no effect.

Build-time checks
-----------------

The build rejects invalid inputs. Assessment consistency is tested
by ``safety_analysis``, see :doc:`wiring` and :doc:`root_cause_assessment`:

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - Input
     - Fails when
   * - ``$FailureMode``
     - An ``fm*`` argument is not a fully qualified name
       (``Package.RecordName``).
   * - ``$RootCause``
     - Its alias is not a plain TRLC identifier (no ``.``), or the same alias
       is used with different titles.
   * - ``$TransferInGate``
     - Its target is missing or ambiguous, the explicit label does not match
       the destination, its alias is used by another transfer gate or node of
       the diagram, or following the transfer creates a cycle.
   * - ``$TransferOutEvent``
     - Its alias is invalid or duplicates another transfer-out alias, or it
       has no alias argument.

Fixing a finding
----------------

Fix a traceability error by making the reference explicit: the assessment must
import the generated root cause package (the ``fta_package`` of the
``safety_analysis`` target) and reference the ``RootCause`` record by name, e.g.
``sample_safety_analysis_fta.JustBadLuck``. See :doc:`root_cause_assessment`.
