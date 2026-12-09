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
warnings so work in progress still builds. It is a workflow setting, not a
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
      still fails. A ``release`` element rejects ``development`` units and
      architectural designs.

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
     - A test target without an executable (e.g. a filegroup) fails the build;
       traceability findings fail ``bazel test``.
     - The test is skipped with a warning; traceability findings are warnings.
   * - ``architectural_design``
     - Validation findings fail ``bazel test //pkg:<name>``; ``bazel build``
       does not run them.
     - Findings are warnings; TRLC errors in the generated API records still
       fail.
   * - ``dependable_element``
     - Build fails on certified-scope and integrity-level violations, on a
       ``development`` unit or architectural design inside the element, and on
       test case coverage lock drift. Architecture, ASIL-coverage, version-pin
       and traceability findings fail ``bazel test``.
     - All of these are warnings.
   * - ``safety_analysis``
     - Diagram and TRLC check findings, including a ``FailureMode`` without
       ``interface``, fail ``bazel test``.
     - Findings are warnings.

A ``release`` element rejects ``development`` units because such a unit only
warns in its verdict test. ``dependability_analysis`` is not a test; its
``maturity`` is deprecated and has no effect, the ``dependable_element`` tests
the traceability.

Malformed input and invalid attribute values still fail in ``development``. The
checks themselves are described in :doc:`../reference/checks` and
:doc:`verification`; each validator failure is linked to its specification from
the :doc:`findings index <../reference/findings>`.

For more tool detail, pass ``--//bazel/rules/rules_score:verbosity=debug``.
Levels are ``warn`` (default), ``info``, ``debug`` and ``trace``.
