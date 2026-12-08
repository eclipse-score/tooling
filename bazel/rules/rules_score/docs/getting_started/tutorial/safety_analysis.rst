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

Step 5 — Safety Analysis
========================

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`pencil;1em` What we do

      Derive failure modes from the public API, split them into root causes
      with a fault tree, assess every root cause with a measure.

   .. grid-item-card:: :octicon:`light-bulb;1em` Why do we do it

      A SEooC is a leaf of the system FMEA. The integrator needs to know how it
      can fail and what prevents it.

   .. grid-item-card:: :octicon:`verified;1em` What does it solve?

      Public methods nobody analysed, failure modes without causes, root causes
      left open. Each gap fails ``bazel test``.

.. tab-set::

   .. tab-item:: Failure mode

      One ``FailureMode`` per effect. ``interface`` lists the ``ApiMethod``
      records generated from the public API; ``failureeffect`` states the worst
      case for the caller:

      .. literalinclude:: ../../examples/minimal/safety_analysis/failure_modes.trlc
         :language: trlc
         :lines: 14-

   .. tab-item:: Fault tree

      ``$FailureMode`` names the record; each ``$RootCause`` alias becomes a
      generated ``RootCause`` record in the ``minimal_fta`` package:

      .. tab-set::
         :sync-group: diagram

         .. tab-item:: Rendered
            :sync: rendered

            .. uml:: ../../examples/minimal/safety_analysis/fta_wrong_value_returned.puml
               :align: center
               :alt: Fault tree of the minimal example

         .. tab-item:: PlantUML
            :sync: source

            .. literalinclude:: ../../examples/minimal/safety_analysis/fta_wrong_value_returned.puml
               :language: text
               :start-at: !include

   .. tab-item:: Assessment

      Every root cause is assessed once. The measure is a pinned component
      requirement (``@1``), so a change of the requirement forces a new review:

      .. literalinclude:: ../../examples/minimal/safety_analysis/assessments.trlc
         :language: trlc
         :lines: 14-

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: safety
         :end-before: # tutorial: element

The ``dependable_element`` references the ``dependability_analysis`` target
(:doc:`setup`). Check the chain:

.. code-block:: shell

   bazel test //:my_dependability_analysis //:my_element

.. note::

   A root cause that does not apply needs no measure: set ``measures = []`` and
   give the reason in ``rationale``. A condition only the integrator can
   guarantee becomes an Assumption of Use instead of a component requirement.

.. hint::

   **Guidewords, AND gates, Assumptions of Use?** The
   :doc:`dependability analysis guide <../../user_guide/dependability_analysis>`
   walks through the full analysis.

.. button-ref:: build
   :ref-type: doc
   :color: primary

   Next: build
