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


Tutorial: Your First Dependable Element
========================================

Build a minimal **Safety Element out of Context (SEooC)** by following the
tested example at
`bazel/rules/rules_score/examples/minimal/ <https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score/examples/minimal>`_
(a standalone Bazel module). Run the commands from that directory.

Follow the evidence trail from requirements to a checked, buildable SEooC. Each
step states what we do, why we do it and what it solves:

.. steps::

   .. step:: Set the frame

      See how the ``dependable_element`` gathers the work products.
      → :doc:`setup`

   .. step:: State the need

      Add versioned TRLC requirements down to the component and wire their targets.
      → :doc:`requirements`

   .. step:: Sketch the structure

      Draw components, units and the public API, then mirror them in Bazel.
      → :doc:`architecture`

   .. step:: Match design to code

      Describe a unit with PlantUML; compare it with C++ in tests.
      → :doc:`unit_design`

   .. step:: Prove the links

      Tag tests with requirements and lock the coverage claim.
      → :doc:`validation`

   .. step:: Analyse the failures

      Derive failure modes from the public API, trace root causes, assess them.
      → :doc:`safety_analysis`

   .. step:: Build the evidence

      Generate the docs, then run ``bazel test //...``.
      → :doc:`build`

.. button-ref:: setup
   :ref-type: doc
   :color: primary

   Start the tutorial

.. toctree::
   :hidden:
   :maxdepth: 2

   setup
   requirements
   architecture
   unit_design
   validation
   safety_analysis
   build
