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

Traceability
============

The report connects requirements, design, tests and safety analysis. A
``dependable_element`` test enforces its traceability rules against that
report. This page shows the links that the build checks and how the report
presents them.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Each requirement needs design and evidence behind it, and each piece of
      evidence a requirement that it serves.

   .. grid-item-card:: :octicon:`tools;1em` How

      Trace by annotation and by attribute: requirement links in the TRLC
      files, ``lobster-tracing`` in tests, ``FailureMode.interface`` in the
      safety analysis.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A report with the full chain, and a failing ``bazel test`` when a link is
      missing.

The tracing policy
------------------

.. graphviz::

   digraph tracing_policy {
      rankdir=TB;
      node [shape=box, style=filled, fontname="Helvetica", margin="0.3,0.1"];
      edge [arrowhead=open];

      "Assumed System Requirements" [fillcolor="#2196F3", fontcolor="white"];
      "Feature Requirements" [fillcolor="#2196F3", fontcolor="white"];
      "Received AoUs" [fillcolor="#2196F3", fontcolor="white"];
      "Forwarded AoUs" [fillcolor="#2196F3", fontcolor="white"];
      "Component Requirements" [fillcolor="#2196F3", fontcolor="white"];
      "Unit Test" [fillcolor="#FF9800", fontcolor="white"];
      "Integration Test" [fillcolor="#FF9800", fontcolor="white"];
      "Manual Analysis" [fillcolor="#FF9800", fontcolor="white"];
      "Test Case Coverage" [fillcolor="#FF9800", fontcolor="white"];
      "Architecture" [fillcolor="#4CAF50", fontcolor="white"];
      "Public API" [fillcolor="#4CAF50", fontcolor="white"];
      "Failure Modes" [fillcolor="#2196F3", fontcolor="white"];
      "Assumptions of Use" [fillcolor="#2196F3", fontcolor="white"];
      "Root Causes" [fillcolor="#FF9800", fontcolor="white"];
      "Root Cause Assessments" [fillcolor="#2196F3", fontcolor="white"];
      "Forwarded AoUs" -> "Received AoUs";
      "Feature Requirements" -> "Assumed System Requirements";
      "Component Requirements" -> "Feature Requirements";
      "Component Requirements" -> "Assumed System Requirements" [style=dashed];
      "Component Requirements" -> "Received AoUs";
      "Manual Analysis" -> "Received AoUs";
      "Unit Test" -> "Component Requirements";
      "Integration Test" -> "Component Requirements";
      "Test Case Coverage" -> "Component Requirements";
      "Architecture" -> "Component Requirements";
      "Failure Modes" -> "Public API";
      "Root Causes" -> "Failure Modes";
      "Root Cause Assessments" -> "Root Causes";
      "Root Cause Assessments" -> "Assumptions of Use";
   }

An arrow points from the traced item to the item it refers to. The dashed link
permits direct derivation from an assumed-system requirement.

.. _part-traceability:

Parts of the chain
~~~~~~~~~~~~~~~~~~

Two tests check their part of the chain before the element is assembled. Their
``maturity`` decides whether findings fail or warn.

- ``component``, including nested components: every component requirement needs
  architecture and a unit or integration test, and every such test needs a
  component requirement.
- ``safety_analysis``: every public API method needs a failure mode, every
  failure mode a root cause and every root cause an assessment.

Where each chain is written:

.. list-table::
   :header-rows: 1
   :widths: 40 60

   * - Chain
     - Guide
   * - Assumed system, feature and component requirements
     - :doc:`../requirements`
   * - Received and forwarded assumptions of use, manual analysis
     - :doc:`../assumptions_of_use`
   * - Architecture to component requirements, public API to failure modes
     - :doc:`../architectural_design`
   * - Failure modes, root causes and assessments
     - :doc:`../dependability_analysis`
   * - Unit tests, integration tests, test case coverage
     - :doc:`writing_tests`, :doc:`test_case_coverage`

Staging of requirements
-----------------------

An assumed-system requirement must be covered by a feature or component
requirement: an uncovered one fails the traceability test with
``maturity = "release"`` and only warns with ``"development"``. ASR documents
are staged only for the ``assumed_system_requirements`` targets listed in the
``requirements`` of the ``dependable_element``.

The report
----------

The ``dependable_element`` build renders the report below
``<dependable-element>_index/traceability_report/``, with pages such as
``unit_test.html`` and ``test_case_coverage.html``. Each entry links to the
items it traces and names its source. Traceability completeness is not verification success: a passed
review or test is a separate result, see :doc:`running`.

Instances of a parameterized or typed GoogleTest with identical report details
share one dropdown with their count; every instance keeps its anchor.

Source links
~~~~~~~~~~~~

An entry shows its source as ``<path>:<line>``. Records that Bazel generates
from diagrams, the public API methods and the root causes, point at the
``.puml`` line they come from, not at the generated TRLC file.

The source is plain text. A stamped build turns it into a link to that line in
the built commit. It needs a script that names the commit, here
``tools/workspace_status.sh``:

.. code-block:: bash

   #!/usr/bin/env bash
   set -euo pipefail
   commit="$(git rev-parse HEAD)"
   prefix="$(git rev-parse --show-prefix)"
   echo "STABLE_GIT_COMMIT ${commit}"
   echo "STABLE_GIT_PREFIX ${prefix}"

and these lines in ``.bazelrc``:

.. code-block:: text

   build:source_links --stamp
   build:source_links --workspace_status_command=tools/workspace_status.sh
   build:source_links --@score_tooling//bazel/rules/rules_score:repository_url=https://github.com/<org>/<repo>

Build with ``--config=source_links``. Files of other modules stay plain text.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every assumed-system
  requirement is covered by a feature or component requirement.
- :octicon:`check-circle-fill;1em;sd-text-success` Every component requirement is
  traced by a test and allocated to the architecture.
- :octicon:`check-circle-fill;1em;sd-text-success` Every public API method is
  referenced by a ``FailureMode``.
- :octicon:`check-circle-fill;1em;sd-text-success` Every received AoU is handled,
  reviewed or forwarded.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Traceability enforcement
     - An item lacks a link of the policy above. ``bazel test`` of the
       ``dependable_element`` runs ``lobster-ci-report`` on the report. Findings
       fail in ``release`` maturity and are warnings in ``development``.
   * - Assumed-system coverage
     - An assumed-system requirement is covered by no feature or component
       requirement.

Rule reference
--------------

- :bzl:obj:`dependable_element`
