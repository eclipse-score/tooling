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

.. _safety-failure-modes:

Failure Modes
=============

A failure mode states how a public API method can fail and what that does to
the caller. It is the FMEA part of the analysis and the root of a
:doc:`fault tree <fault_trees>`. For the overall workflow see
:doc:`../dependability_analysis`.

Applying the fault models
-------------------------

Apply the relevant fault models to each public API method. Ask whether each
failure could occur and violate a safety goal or requirement. The SCORE process
defines the
`fault models <https://eclipse-score.github.io/process_description/main/process_areas/safety_analysis/guidance/fault_models_guideline.html>`_;
``ScoreReq.Guideword`` records their category:

.. list-table::
   :header-rows: 1
   :widths: 14 44 42

   * - Category
     - Examples
     - Guidewords
   * - Message
     - Not sent or received, corrupted, unintended
     - ``LossOfFunction``, ``PartialFunction``, ``Corrupted``,
       ``UnintendedFunction``
   * - Timing
     - Too early or late; duration boundary violated (also for messages)
     - ``TooEarly``, ``TooLate``
   * - Execution
     - Wrong result, too slow or fast, lost, incomplete or arbitrary execution
     - ``Wrong``, ``DelayedFunction``, ``ExceedingFunction``,
       ``ArbitraryExecution``, ``LossOfFunction``, ``PartialFunction``

The methods come from the ``public_api`` diagrams of the
:doc:`architectural design <../architectural_design>`; how to read the sequences
and units behind a method is in :doc:`design_inputs`.

Recording a failure mode
------------------------

Record each failure mode as a ``ScoreReq.FailureMode`` in a ``.trlc`` file. The
TRLC ``package`` name is free; it is neither derived from the Bazel target name
nor enforced (only the generated ``<fta_package>`` is fixed, see
:doc:`fault_trees`):

.. tab-set::
   :sync-group: failure-mode

   .. tab-item:: TRLC
      :sync: trlc

      .. literalinclude:: ../../examples/seooc/safety_analysis/sample_safety_analysis_failure_modes.trlc
         :language: trlc
         :caption: examples/seooc/safety_analysis/sample_safety_analysis_failure_modes.trlc
         :start-at: package
         :end-before: ScoreReq.FailureMode SampleFailureMode2

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/seooc/safety_analysis/BUILD.txt
         :language: starlark
         :caption: examples/seooc/safety_analysis/BUILD
         :start-at: failure_modes(
         :end-at: )

.. list-table::
   :header-rows: 1
   :widths: 25 75

   * - Attribute
     - Meaning
   * - ``guidewords``
     - One or more ``Guideword`` values classifying the failure.
   * - ``description``
     - What goes wrong.
   * - ``failureeffect``
     - Consequence for the caller or system.
   * - ``interface``
     - Optional. ``ApiMethod`` records of the affected public API methods,
       written ``<package>.<record>``.
   * - ``safety``
     - ASIL of the safety goal the failure mode can violate.
   * - ``version``
     - Counter; increment on every content change.
   * - ``rationale``
     - Optional. Why the failure mode is considered relevant.

Describe ``failureeffect`` from the caller or system perspective, in worst-case
terms relative to the safety goal. "Returns a stale value that the controller
uses to actuate" is a usable effect; "function returns wrong data" is not.

Linking to the public API
-------------------------

The ``ApiMethod`` records live in the TRLC package set by
``architectural_design(package = ...)``, see :ref:`api-method-records`. Their
names are ``<namespace>_<Interface>_<method>`` with ``.`` replaced by ``_``.
Import that package in the failure mode file and add the
``architectural_design`` target to ``failure_modes.deps``.

Every ``ApiMethod`` must be referenced by at least one failure mode; one failure
mode may reference several methods. The check needs the ``arch_design`` of the
``dependability_analysis``, see :doc:`wiring`.

The record's fully qualified name, ``SampleLibrary.SampleFailureMode``
(package plus record name), is what the ``$FailureMode`` node of its fault tree
names; see :doc:`fault_trees`.

.. seealso::

   :bzl:obj:`failure_modes`
