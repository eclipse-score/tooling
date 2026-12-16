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

Maturity and Findings
=====================

``release`` (default) is strict; ``development`` turns selected findings into
warnings so work in progress can still be tested. It is a workflow setting, not a
blanket "ignore errors" switch. Switch back to ``release`` before
certification.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Work in progress rarely satisfies every check. A single switch keeps the
      build usable without hiding what is still open.

   .. grid-item-card:: :octicon:`tools;1em` How

      Set ``maturity = "development"`` on a target while it is incomplete.
      The default ``release`` stays strict.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Selected findings become warnings in ``development``; malformed input
      still fails. A ``release`` element rejects ``development`` units,
      architectural designs, unit designs and safety analyses.

.. list-table::
   :header-rows: 1
   :widths: 20 40 40

   * - Target
     - ``release``
     - ``development``
   * - Requirements targets
     - Version-pin findings fail ``bazel test //pkg:<name>``; independent of
       the element's ``maturity``.
     - Version-pin findings are warnings; TRLC errors still fail.
   * - ``unit``
     - Validation findings fail the unit verdict test; the implementation must
       parse.
     - Findings are warnings; C++ parse errors are tolerated.
       ``allow_parse_errors`` tolerates them in a ``release`` unit without
       downgrading findings.
   * - ``component``
     - Test case coverage lock drift and traceability findings fail
       ``bazel test``. A test target without an executable (e.g. a filegroup)
       fails the build.
     - The test is skipped with a warning; lock drift and traceability
       findings are warnings.
   * - ``unit_design``
     - A rejected diagram fails the docs build.
     - A rejected diagram emits a warning and SARIF finding; its PlantUML error SVG is
       embedded in the docs.
   * - ``architectural_design``
     - Validation findings fail ``bazel test //pkg:<name>``; ``bazel build``
       does not run them. A rejected diagram fails the docs build.
     - Validation findings are warnings; TRLC errors in the generated API records still
       fail. A rejected diagram emits a warning and SARIF finding; its PlantUML error SVG is
       embedded in the docs.
   * - ``dependable_element``
     - Certified-scope, integrity-level, maturity, architecture, ASIL-coverage,
       version-pin and traceability findings fail ``bazel test``.
     - These findings are warnings; malformed inputs still fail.
   * - ``safety_analysis``
     - Diagram and TRLC check findings, including a ``FailureMode`` without
       ``interface``, fail ``bazel test``. A rejected FTA fails the docs build.
     - Test findings are warnings. A rejected FTA emits a warning and SARIF finding; its
       PlantUML error SVG is embedded in the docs.

A ``release`` element rejects ``development`` units, architectural designs, unit
designs and safety analyses, because they only warn or embed error diagrams. ``dependability_analysis`` is not a test; its
``maturity`` is deprecated and has no effect, the ``dependable_element`` tests
the traceability.

Malformed input and invalid attribute values still fail in ``development``. The
checks themselves are described in :doc:`../reference/checks` and
:doc:`verification`; each validator failure is linked to its specification from
the :doc:`findings index <../reference/findings>`.

For more tool detail, pass ``--//bazel/rules/rules_score:verbosity=debug``.
Levels are ``warn`` (default), ``info``, ``debug`` and ``trace``.

Where Findings Appear
---------------------

Findings are reported by the verdict test, not by the build. In ``development``
they are warnings in the test log; pass ``--test_output=all`` to see them for
passing tests. A ``dependable_element`` also writes them to
``structural_findings.txt`` in its ``score_index`` output group.

PlantUML render findings are separate from verdict-test findings. Collect parser and render
diagnostics with:

.. code-block:: bash

   bazel build --keep_going --output_groups=sarif //...

This collects cached SARIF outputs even when Bazel action stderr is unavailable on a cache hit.
A finding names the workspace path of the diagram and the line of the source, counted from
the ``@startuml`` line. A diagram that includes files of the docs tree gets no line, because
PlantUML does not name the file of an error.

Upgrading
---------

Changes that fail builds that passed before:

- ``bazel build //:<name>`` no longer builds the HTML site; build
  ``//:<name>_doc`` or the ``rules_score_docs`` output group.
- Findings fail ``bazel test``, not ``bazel build``.
- Test case coverage lock drift fails ``bazel test //:<component>`` at the
  component's ``maturity``, no longer the build. ``bazel test //:<name>`` of the
  ``dependable_element`` does not report it; run ``bazel test //...``.
- A ``release`` element rejects ``development`` components, unit designs, safety
  analyses and ``development`` dependable-element dependencies.
- ``DependableElementInfo.label`` is the label of the public ``<name>`` target.
