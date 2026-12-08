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

Own AoUs
========

An *own AoU* is a condition this element places on its dependees. It is defined
here and goes to every element that lists this element in ``deps``. For the
overview see :doc:`../assumptions_of_use`; for the other direction see
:doc:`received`.

Defining AoUs
-------------

An AoU is a TRLC record in an ``assumptions_of_use`` target. The AoU has no
``derived_from`` or ``satisfies`` field; its traceability is established at the
Bazel level through the ``deps`` attribute of the ``assumptions_of_use`` rule.

.. tab-set::
   :sync-group: aou

   .. tab-item:: TRLC
      :sync: trlc

      .. literalinclude:: ../../examples/seooc/docs/aous.trlc
         :language: trlc
         :caption: examples/seooc/docs/aous.trlc
         :start-at: package

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/seooc/docs/BUILD.txt
         :language: starlark
         :caption: examples/seooc/docs/BUILD
         :start-at: assumptions_of_use(
         :end-at: )

An AoU does not reference a root cause. The root cause assessment references the
AoU, see the next section.

Preventing a root cause
-----------------------

An own AoU closes a root cause of a ``safety_analysis`` fault tree when a
``RootCauseAssessment`` lists it, with its version, in ``measures``. The
obligation to prevent the root cause moves to the integrator:

.. tab-set::
   :sync-group: assessment

   .. tab-item:: TRLC
      :sync: trlc

      .. literalinclude:: ../../examples/seooc/safety_analysis/sample_safety_analysis_assessments.trlc
         :language: trlc
         :caption: examples/seooc/safety_analysis/sample_safety_analysis_assessments.trlc
         :start-at: package
         :end-before: ScoreReq.RootCauseAssessment JustBadLuckAssessed

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/seooc/safety_analysis/BUILD.txt
         :language: starlark
         :caption: examples/seooc/safety_analysis/BUILD
         :start-at: safety_analysis(
         :end-at: )

The ``safety_analysis`` target lists the ``assumptions_of_use`` target in
``safety_measures`` and the assessments in ``assessments``. The
``assumptions_of_use`` target needs no dependency on the analysis.

Exposing AoUs to dependees
--------------------------

The ``dependable_element`` has no AoU attribute. Its own AoUs are the
``assumptions_of_use`` targets listed in ``safety_measures`` by the
``safety_analysis`` targets of its ``dependability_analysis``.

- An AoU is exposed once, however many safety analyses list it.
- An ``assumptions_of_use`` target that no ``safety_analysis`` lists is neither
  rendered nor forwarded.
- Without a safety analysis, an element has no own AoUs.

An own AoU must not be a ``derived_from`` source of a ``CompReq``; only received
AoUs are. The TRLC model does not enforce this.

Rule reference
--------------

- :bzl:obj:`assumptions_of_use`
- :bzl:obj:`safety_analysis`
- :bzl:obj:`dependable_element`
