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

:html_theme.sidebar_secondary.remove:

Rules SCORE for Bazel
=====================

Build and document a Safety Element out of Context with requirements, design,
implementation, tests and safety analysis as Bazel targets.

.. button-ref:: getting_started/index
   :ref-type: doc
   :color: primary

   Get started

.. grid:: 1 2 2 3
   :gutter: 3

   .. grid-item-card:: :octicon:`rocket;1em` Getting Started
      :link: getting_started/index
      :link-type: doc

      Learn the concepts and build a minimal dependable element.

   .. grid-item-card:: :octicon:`book;1em` User Guide
      :link: user_guide/index
      :link-type: doc

      Work with requirements, design, verification and documentation.

   .. grid-item-card:: :octicon:`search;1em` Reference
      :link: reference/index
      :link-type: doc

      Look up rules, tools and findings.

   .. grid-item-card:: :octicon:`tools;1em` Development
      :link: development/index
      :link-type: doc

      Explore implementation, tests and contributor guidance.

   .. grid-item-card:: :octicon:`shield-check;1em` Tool Qualification
      :link: qualification/index
      :link-type: doc

      Review tool requirements and qualification evidence.

Know what runs
--------------

.. grid:: 1 1 2 2
   :gutter: 3

   .. grid-item-card:: Build checks
      :link: automatic-validations
      :link-type: ref
      :link-alt: Build-time checks

      :bdg-primary:`BUILD` Structure, dependency scope and coverage lock.

   .. grid-item-card:: Test checks
      :link: automatic-validations
      :link-type: ref
      :link-alt: Test-time checks

      :bdg-success:`TEST` Requirements, design verdicts and traceability.

.. toctree::
   :hidden:

   getting_started/index
   user_guide/index
   reference/index
   development/index
   qualification/index
