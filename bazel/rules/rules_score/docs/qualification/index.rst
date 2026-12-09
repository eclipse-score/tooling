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

Tool Qualification
==================

This section documents the tool qualification of ``rules_score`` following
ISO 26262 principles. The qualification chain is:

.. code-block:: text

   Use Cases → Potential Errors → Tool Requirements → Source Code / Tests

Use cases define the goals users achieve with the tool. Potential errors
describe hypothetical bugs that could impact those use cases. Tool
requirements specify what the tool shall do to mitigate potential errors,
and are traced to source code (via lobster-trace tags) and test cases
(via record properties).

The :doc:`validator specifications <../development/validator_specs>` describe
the behavior checked by the diagram validators.

.. grid:: 1 1 2 2
   :gutter: 3

   .. grid-item-card:: Use cases
      :link: ../requirements/use_cases_rst
      :link-type: doc
      :link-alt: Use cases

      See the goals users achieve with the tool.

   .. grid-item-card:: Potential errors
      :link: ../requirements/potential_errors_rst
      :link-type: doc
      :link-alt: Potential errors

      Review hypothetical tool failures.

   .. grid-item-card:: Tool requirements
      :link: ../requirements/tool_requirements_rst
      :link-type: doc
      :link-alt: Tool requirements

      Find the requirements that mitigate those failures.

   .. grid-item-card:: Validation core requirements
      :link: ../requirements/validation_core_requirements_rst
      :link-type: doc
      :link-alt: Validation core requirements

      Inspect requirements for diagram validation.

   .. grid-item-card:: Traceability report
      :link: ../requirements/traceability_rst/index
      :link-type: doc

      Follow requirements to code and tests.

   .. grid-item-card:: Quality report
      :link: quality_report
      :link-type: doc

      Review qualification evidence.

.. toctree::
   :hidden:
   :maxdepth: 1
   :caption: Requirements

   Use Cases <../requirements/use_cases_rst>
   Potential Errors <../requirements/potential_errors_rst>
   Tool Requirements <../requirements/tool_requirements_rst>
   Validation Core Requirements <../requirements/validation_core_requirements_rst>

.. toctree::
   :hidden:
   :maxdepth: 1
   :caption: Evidence

   Traceability Report <../requirements/traceability_rst/index>
   quality_report
