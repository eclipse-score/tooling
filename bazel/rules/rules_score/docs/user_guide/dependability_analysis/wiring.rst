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

The safety analysis is wired through the ``failure_modes`` and ``safety_analysis``
targets, bound to the design by the ``dependability_analysis`` of the dependable
element. For the concepts see :doc:`../dependability_analysis`.

.. literalinclude:: ../../examples/seooc/safety_analysis/BUILD.txt
   :language: starlark
   :caption: examples/seooc/safety_analysis/BUILD
   :start-at: filegroup(

- ``failure_modes`` holds the ``FailureMode`` records and, via ``deps``, the
  ``ApiMethod`` records of the ``architectural_design`` they reference.
  ``safety_analysis`` requires a failure mode for each of these methods.
- ``safety_analysis`` generates the root cause package, named by its
  ``fta_package`` attribute (default: derived from the target name), with the
  ``RootCause`` records from ``srcs``, which need distinct file names. It
  also lists the failure modes, the assessments (which reference the root
  causes) and the ``safety_measures`` they may list (``assumptions_of_use``,
  ``component_requirements`` or ``assumed_system_requirements`` targets). The
  measures do not reference root causes, so they need no dependency on the
  analysis; :doc:`../assumptions_of_use` covers the ``assumptions_of_use``
  target and the own AoUs derived from ``safety_measures``.

Raw ``.trlc`` files in ``assessments`` may only hold ``RootCauseAssessment``
records. ``bazel test`` of ``safety_analysis`` runs the strict diagram, TRLC
consistency and traceability checks, see :doc:`checks`.

.. note::

   ``safety_analysis`` is a test rule: ``bazel build`` renders the page and
   does not fail on findings, ``bazel test`` does. A ``failure_modes`` target has
   no page of its own; its records appear on the ``safety_analysis`` page.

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

``arch_design`` supplies the ``ApiMethod`` records to the traceability check of
the ``dependable_element``. Without it, the element does not check that every
public method has a failure mode. The ``dependable_element`` lists the target in
``dependability_analysis``. The ``dependability_analysis`` is not a test and
builds no report (it is ``testonly``, like ``safety_analysis``). Setting its
``maturity`` is deprecated and has no effect.

The dependable element stages the pages of each ``safety_analysis`` below
``dependability_analysis/<label path>/``: ``safety_analysis.rst`` and the
diagrams under their own file names, e.g. ``sample_fta.puml``. A
``dependability_analysis`` may list several ``safety_analysis`` targets; their
pages do not collide, because each has its own label path. Items shared by several
safety analyses, such as the same AoU, are kept once.

Rendered page
-------------

``bazel build`` of the ``<name>_doc`` target produces the documentation and the traceability
report. The ``safety_analysis.rst`` page is organized by failure mode:

- an overview table with guidewords, ASIL and interface of every failure mode,
- one section per failure mode, with a card per root cause that shows the
  rationale and the measures of its assessment,
- every fault tree diagram once, and
- the safety measures, ``AoU`` and ``CompReq``, and an ``AssumedSystemReq``
  only if an assessment lists it.

A failure mode without root cause and a root cause without assessment still
render, the latter as *Not assessed*; an assessment without measures renders as
*Not applicable*. Rendering does not fail on such findings, the checks do, see
:doc:`checks`.

.. seealso::

   :bzl:obj:`failure_modes`
   :bzl:obj:`safety_analysis`
   :bzl:obj:`dependability_analysis`
