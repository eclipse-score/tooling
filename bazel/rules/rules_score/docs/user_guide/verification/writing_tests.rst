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

Writing Unit Tests
==================

Unit tests in ``rules_score`` are written with **GoogleTest** and built with
``cc_test``. Each test case that covers a component requirement carries a
``lobster-tracing`` annotation, so that the build can link the test back to the
requirement.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A test that no requirement refers to is not evidence, and a requirement
      that no test refers to is unverified.

   .. grid-item-card:: :octicon:`tools;1em` How

      Call ``RecordProperty`` in the test body with the requirement IDs and a
      Given/When/Then description, or name the test after the pattern.

   .. grid-item-card:: :octicon:`verified;1em` Result

      The traceability report lists every annotated test with its description
      and the requirements it covers.

Annotating tests
----------------

Call ``RecordProperty`` inside the test body next to the respective code blocks:

.. literalinclude:: ../../examples/seooc/unit_1/foo_test.cpp
   :language: cpp
   :start-at: TEST(Foo, GetNumber) {
   :end-before: // Specified by a formal

.. list-table::
   :header-rows: 1
   :widths: 20 15 65

   * - Property
     - Required
     - Description
   * - ``lobster-tracing``
     - yes
     - Comma-separated requirement IDs; links the test to one or more ``CompReq`` records
   * - ``given``
     - with coverage lock
     - Initial state / precondition
   * - ``when``
     - no
     - Action or event under test
   * - ``then``
     - with coverage lock
     - Expected outcome
   * - ``test-spec``
     - no
     - Bazel label of a ``test_specification`` target; replaces ``given``/``when``/``then``
       (see :doc:`test_specifications`)

A test case that is part of a coverage lock (see :doc:`test_case_coverage`)
needs a ``given`` and a ``then``, or a ``test-spec``. The ``when`` is always
optional.

A test without ``lobster-tracing`` has no traceability and is not included in
coverage tracking.

Attaching tests
---------------

List the test targets in ``unit(tests = [...])``. Tests of a component, which
verify the interplay of its units, go to ``component(tests = [...])``:

.. literalinclude:: ../../examples/seooc/unit_1/BUILD.txt
   :language: starlark
   :start-at: unit(
   :end-at: )

A ``dependable_element`` report renders every annotated test on its **Unit
Test** page at ``<dependable-element>_index/traceability_report/unit_test.html``.
The entry shows its Given/When/Then text (or its ``test-spec`` reference), links
to the traced requirements, and links back to the test source.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every test that covers a
  component requirement sets ``lobster-tracing``.
- :octicon:`check-circle-fill;1em;sd-text-success` Every test in a coverage lock
  has a Given and a Then, or a ``test-spec``.
- :octicon:`check-circle-fill;1em;sd-text-success` A test sets all of
  ``given``/``when``/``then`` or none of them.
- :octicon:`check-circle-fill;1em;sd-text-success` The test target is listed in
  ``tests`` of the ``unit`` or ``component``.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Test traceability
     - A requirement has no test, see :doc:`traceability`. A test without
       ``lobster-tracing`` is not part of the traceability at all.
   * - Given/Then presence
     - A test case in a coverage lock has no Given or no Then and no resolvable
       ``test-spec``, see :doc:`test_case_coverage`.

Rule reference
--------------

- :bzl:obj:`unit`
- :bzl:obj:`component`
