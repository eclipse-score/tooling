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
assessments is complete. Two tests share the work: ``bazel test`` of the
``dependability_analysis`` checks everything down to the root causes, the
traceability report of the ``dependable_element`` checks the last link. The
complete list of checks is in :doc:`../../reference/checks`.

.. code-block:: text

   ApiMethod (public_api.trlc) <- FailureMode.interface
                                      |
                                  $FailureMode
                                      |
                               AND / OR gate(s)
                                      |
                                  $RootCause <- RootCauseAssessment.root_causes
                                                       |
                                                 CompReq / AoU

Dependability analysis test
---------------------------

``bazel test`` of the ``dependability_analysis`` target (e.g.
``bazel test //:sample_dependability_analysis`` in the SEooC example) builds
the fault trees and fails if:

- an ``ApiMethod`` is referenced by no ``FailureMode``,
- a ``$FailureMode`` names a fully qualified name that matches no
  ``FailureMode`` record,
- a ``$RootCause`` alias is not a plain TRLC identifier (dotted
  ``Package.Name`` aliases are rejected),
- a ``FailureMode`` is defined but no ``$RootCause`` hangs under a
  ``$FailureMode`` covering it.

With ``maturity = "development"`` on the ``dependability_analysis``, a failed
traceability check is a warning instead of an error.

Dependable element traceability
-------------------------------

The last link, ``$RootCause`` to ``RootCauseAssessment``, is checked by the
traceability report of the enclosing ``dependable_element``
(:doc:`../verification`). A root cause listed in no assessment's ``root_causes``
is reported as *missing reference to Root Cause Assessments*, and so is an own
``AoU`` that no assessment lists. With the ``dependable_element``'s
``maturity = "release"`` (default) this fails ``bazel test`` of the
``dependable_element``; ``development`` reports a warning.

Build-time checks
-----------------

The build itself rejects inconsistent inputs, see :doc:`wiring`,
:doc:`fault_trees` and :doc:`root_cause_assessment`:

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - Input
     - Fails when
   * - Assessment
     - It references a root cause no ``fault_trees`` target generates, lists a
       measure that is no ``AoU`` or ``CompReq`` of ``safety_measures``, or its
       ``safety`` is below that of a covered failure mode or above that of a
       measure.
   * - Root cause
     - Several assessments list it.
   * - ``$TransferInGate``
     - Its target is no failure mode, is covered by no or several
       ``$FailureMode``, or leads back to the transferring tree.

Fixing a finding
----------------

Fix a traceability error by making the reference explicit: the assessment must
import the generated ``<fta_package>`` package (the ``fta_package`` of the
``fault_trees`` target) and reference the ``RootCause`` record by name, e.g.
``sample_safety_analysis_fta.JustBadLuck``. See :doc:`root_cause_assessment`.
