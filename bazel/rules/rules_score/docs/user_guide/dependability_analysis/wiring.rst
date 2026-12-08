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

.. _safety-wiring:

Bazel Wiring
============

The safety analysis is wired through four targets, from the failure modes up to
the dependable element. For the concepts see :doc:`../dependability_analysis`.

.. literalinclude:: ../../examples/seooc/safety_analysis/BUILD.txt
   :language: starlark
   :caption: examples/seooc/safety_analysis/BUILD
   :start-at: filegroup(

Three targets avoid a dependency cycle:

- ``failure_modes`` holds the ``FailureMode`` records and, via ``deps``, the
  ``ApiMethod`` records of the ``architectural_design`` they reference.
- ``fault_trees`` generates the ``<fta_package>`` package with the
  ``RootCause`` records that reference the failure modes.
- ``safety_analysis`` lists the failure modes, the assessments (which
  reference the root causes) and the ``safety_measures`` they may list. The
  measures do not reference root causes, so they need no ``fault_trees`` dep;
  :doc:`../assumptions_of_use` covers the ``assumptions_of_use`` target and the
  own AoUs derived from ``safety_measures``.

Raw ``.trlc`` files in ``assessments`` may only hold ``RootCauseAssessment``
records. The build fails when an assessment references a root cause that no
``fault_trees`` target generates, lists a measure that is not an ``AoU`` or
``CompReq`` of ``safety_measures``, or when a root cause is listed by more than
one assessment. A root cause whose failure mode is not in ``failure_modes``
fails the build too.

Binding to the design
---------------------

The ``dependability_analysis`` target of the dependable element references the
``safety_analysis`` target and the ``architectural_design`` whose public API it
analyses:

.. literalinclude:: ../../examples/seooc/BUILD.txt
   :language: starlark
   :caption: examples/seooc/BUILD
   :start-at: dependability_analysis(
   :end-at: )

``arch_design`` supplies the ``ApiMethod`` records to the traceability check.
Without it, the check that every public method has a failure mode does not run.
The ``dependable_element`` lists the target in ``dependability_analysis``.

The dependable element stages the pages of each ``dependability_analysis``
under its name as ``safety_analysis.rst`` and ``fta.puml``. List one
``safety_analysis`` per ``dependability_analysis``; for several safety
analyses, use several ``dependability_analysis`` targets in the
``dependable_element``. Items shared by several safety analyses, such as the
same AoU, are kept once.

Rendered page
-------------

``bazel build`` of the target produces the documentation and the traceability
report. The ``safety_analysis.rst`` page is organized by failure mode:

- an overview table with guidewords, ASIL and interface of every failure mode,
- one section per failure mode, with a card per root cause that shows the
  rationale and the measures of its assessment,
- every fault tree diagram once, and
- the safety measures, ``AoU`` and ``CompReq``.

A failure mode without root cause and a root cause without assessment still
render, the latter as *Not assessed*; an assessment without measures renders as
*Not applicable*. Rendering does not fail on such findings, the checks do, see
:doc:`checks`.

.. seealso::

   :bzl:obj:`failure_modes`
   :bzl:obj:`fault_trees`
   :bzl:obj:`safety_analysis`
   :bzl:obj:`dependability_analysis`
