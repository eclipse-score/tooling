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

Root Cause Assessments
======================

Finding a root cause is half the job; the other half is showing why it is no
longer a problem. A ``RootCauseAssessment`` does that. It names the root causes
it covers, lists the ``measures`` that address them and argues in its
``rationale`` how those measures work together to prevent the root cause. Every
``$RootCause`` of an FTA is covered by exactly one assessment. See
:doc:`fault_trees` for the diagrams and :doc:`../dependability_analysis` for the
workflow.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A root cause is only closed when measures address it or a reasoning shows
      it cannot occur. The assessment records how.

   .. grid-item-card:: :octicon:`tools;1em` How

      Write one ``RootCauseAssessment`` per group of root causes with a
      ``rationale`` and its ``measures``, and list it in ``safety_analysis``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every root cause has an owner: a ``CompReq``, an ``AoU``, an
      ``AssumedSystemReq`` or a rationale. An unassessed root cause fails the
      traceability test.

Who closes the root cause?
--------------------------

Pick the measures by who has to make sure the root cause does not happen:

.. list-table::
   :header-rows: 1

   * - Measure
     - Use when the root cause is closed by
     - Listed in
   * - None
     - a reasoning why it cannot occur at all, e.g. due to the design
     - ``measures = []`` plus ``rationale``
   * - ``CompReq``
     - the SEooC itself: a runtime or design measure, implemented and tested
       like any other component requirement
     - ``measures`` (versioned)
   * - ``AoU``
     - an obligation only the integrator or caller can guarantee
     - ``measures`` (versioned)
   * - ``AssumedSystemReq``
     - a property the assumed system already guarantees, e.g. a qualified
       platform or a safe state
     - ``measures`` (versioned)

A root cause can have several measures, and the ``rationale`` is where they come
together: one detects the fault, another reacts to it, a third states what the
system must provide. Say which measure covers what and why nothing is left over.

The measures never point at a root cause; only the assessment does. A
``CompReq`` derives from a feature requirement as usual, is allocated to a
component and verified by tests, see :doc:`design_inputs`. An ``AoU`` is a plain
condition that pushes an obligation outward when the SEooC cannot close a root
cause itself, see :doc:`../assumptions_of_use`, which also shows an assessment
that lists one. An ``AssumedSystemReq`` is a statement about the assumed system
that the SEooC relies on.

Recording assessments
---------------------

An assessment imports the generated root cause package, the ``fta_package`` of
the ``safety_analysis``, and references its ``RootCause`` records explicitly
from ``root_causes``. These records assess the root causes of the FTA on
:doc:`fault_trees`:

.. literalinclude:: ../../examples/seooc/safety_analysis/sample_safety_analysis_assessments.trlc
   :language: trlc
   :caption: examples/seooc/safety_analysis/sample_safety_analysis_assessments.trlc
   :start-at: package
   :end-before: ScoreReq.RootCauseAssessment OverrunAssessed

The reference is explicit: the FTA alias ``JustBadLuck`` matches the generated
``sample_safety_analysis_fta.JustBadLuck`` only through ``root_causes``; the
assessment's own name plays no role. ``ShmemCreatedWrongNameAssessed`` lists an
``AoU`` as measure, see :doc:`../assumptions_of_use`.

An ``AssumedSystemReq`` is listed the same way. Pass its
``assumed_system_requirements`` target in ``safety_measures`` and pin the
version:

.. code-block:: text

   ScoreReq.RootCauseAssessment ConfigurationWrongAssessed {
       root_causes = [my_fta.ConfigurationWrong]
       measures = [MySystem.ASR_SafeState@1]
       ...
   }

Rules:

- A root cause is covered by exactly one assessment. Root causes sharing an
  argument may be grouped, as in ``CookiesAndCoffeeAssessed``; listing a root
  cause in two assessments fails the ``safety_analysis`` test.
- ``measures`` is mandatory. An empty list states that the root causes do not
  apply; the ``rationale`` then has to say why.
- ``safety`` is mandatory. It is at least the ASIL of the failure modes of the
  covered root causes and at most the ASIL of each listed measure; otherwise
  the ``safety_analysis`` test fails.
- A measure is an ``AoU``, ``CompReq`` or ``AssumedSystemReq`` of the
  ``safety_measures`` targets (``assumptions_of_use``,
  ``component_requirements`` or ``assumed_system_requirements``). It carries the
  version it was reviewed at (``Package.Name@1``). The traceability report of
  the enclosing ``dependable_element`` flags a measure whose current version
  differs from the pinned one, prompting a new review.
- A root cause without assessment, and an own ``AoU`` that no assessment
  lists, are reported by the same traceability report (see
  :doc:`checks`).

An own ``AoU`` closes a root cause by being listed in an assessment; it is not
a ``derived_from`` source of a ``CompReq``. A received ``AoU`` is handled,
reviewed or forwarded instead, as described in :doc:`../assumptions_of_use`.

.. seealso::

   :bzl:obj:`safety_analysis`
   :bzl:obj:`dependability_analysis`
