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

User Guide
==========

One guide per work product of a dependable element, plus the toolchain setup
for consuming ``rules_score``. Each guide opens with the concept and three
cards: *Why* the work product exists, *How* to create it, and the *Result* the
build checks.

Work products
-------------

.. grid:: 1 1 2 2
   :gutter: 3

   .. grid-item-card:: Requirements
      :link: requirements
      :link-type: doc

      Write and trace the element's requirements.

   .. grid-item-card:: Assumptions of use
      :link: assumptions_of_use
      :link-type: doc

      Record conditions for integration.

   .. grid-item-card:: Architectural design
      :link: architectural_design
      :link-type: doc

      Model structure, behavior and interfaces.

   .. grid-item-card:: Unit design
      :link: unit_design
      :link-type: doc

      Connect designs to implementation.

   .. grid-item-card:: Dependability analysis
      :link: dependability_analysis
      :link-type: doc

      Analyze failures, root causes and measures.

   .. grid-item-card:: Verification
      :link: verification
      :link-type: doc

      Link tests and review coverage.

Supporting guides
-----------------

.. grid:: 1 1 2 2
   :gutter: 3

   .. grid-item-card:: Maturity and findings
      :link: maturity_and_findings
      :link-type: doc

      Understand checks during development and release.

   .. grid-item-card:: Sphinx integration
      :link: documentation
      :link-type: doc

      Configure the documentation toolchain and generated site.

.. toctree::
   :hidden:
   :caption: Work Products
   :maxdepth: 2

   requirements
   assumptions_of_use
   architectural_design
   unit_design
   dependability_analysis
   verification

.. toctree::
   :hidden:
   :caption: Checks
   :maxdepth: 2

   maturity_and_findings

.. toctree::
   :hidden:
   :caption: Integration
   :maxdepth: 2

   documentation
