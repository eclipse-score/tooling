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

Semi-Formal Test Specifications
===============================

Given/When/Then fits short unit tests. For more complex scenarios, such as
multi-step or higher-order tests, a test case references a semi-formal test
specification written in RST instead. The specification is *semi-formal*: its
structure (goal, focus, steps with action and expected result) is checked, its
text is free prose that a reviewer reads. The specification lives in its own
file, is reviewed like any other document, and its content is part of the
coverage lock.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A scenario with several steps, preconditions and expected results does
      not fit into three one-line properties.

   .. grid-item-card:: :octicon:`tools;1em` How

      Write the specification as an RST file, declare it with a
      ``test_specification`` target and reference it from the test with
      ``test-spec``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      The report shows goal, focus and steps of the specification, and the
      coverage lock records them. A reviewer judges whether the test body
      implements them.

Writing the specification
-------------------------

One RST file holds exactly one test specification. Several test cases may
reference the same specification. The file has this structure (the underline
characters are free to choose, comments such as a copyright header are
allowed):

.. code-block:: rst

   Read operation returns a stable value
   =====================================

   Test Goal
   ---------
   Show that the read operation returns the expected value, independent of how
   often and through which kind of reference it is called.

   Test Focus
   ----------
   - interface behavior of ``Foo::GetNumber``
   - repeated reads through mutable and const references

   Test Steps
   ----------

   Step 1: First read
   ~~~~~~~~~~~~~~~~~~
   :Precondition: A default-constructed ``Foo`` instance exists.
   :Action: Call ``GetNumber`` once.
   :Expected: The returned value is 42.

   Step 2: Repeated read through a const reference
   ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
   :Action: Call ``GetNumber`` again through a const reference.
   :Expected: The returned value is still 42.

.. list-table::
   :header-rows: 1
   :widths: 25 15 60

   * - Section / field
     - Required
     - Description
   * - Title
     - yes
     - Exactly one top-level section; its subsections are the ones below
   * - ``Test Goal``
     - yes
     - What the test shall show
   * - ``Test Focus``
     - no
     - Aspects the test concentrates on, e.g. fault injection or boundary values
   * - ``Test Steps``
     - yes
     - One subsection per step (at least one), each with a field list
   * - ``:Precondition:``
     - no
     - State that must hold before the step
   * - ``:Action:``
     - yes
     - What the step does
   * - ``:Expected:``
     - yes
     - The expected outcome of the step

Any other content (unknown sections or fields, text outside the sections) is an
error, so that everything a reviewer reads in the file also ends up in the lock.

Declaring and referencing it
----------------------------

Declare the file with a ``test_specification`` target and list it in the
``test_specs`` of the unit whose tests reference it:

.. code-block:: starlark

   test_specification(
       name = "get_number_spec",
       src = "get_number_spec.rst",
   )

   unit(
       name = "unit_1",
       ...
       tests = [":unit_1_test"],
       test_specs = [":get_number_spec"],
   )

A test case references the specification by its Bazel label with the
``test-spec`` property, spelled as in the unit's ``test_specs``. A package-relative
entry such as ``":get_number_spec"`` in ``//unit_1`` is spelled
``//unit_1:get_number_spec``:

.. literalinclude:: ../../examples/seooc/unit_1/foo_test.cpp
   :language: cpp
   :start-at: TEST(Foo, GetNumberRepeatedly) {
   :end-before: TEST(Foo, IsFinal) {
   :emphasize-lines: 4

- A specification replaces Given/When/Then completely. If the test also sets
  ``given``/``when``/``then`` or its name follows the Given/When/Then pattern, that
  text is ignored and a warning is printed.
- The ``test_specification`` may live in another package (grant ``visibility`` to
  the unit's package) or in another repository. A spec of another repository is
  listed and referenced with the repository name the unit's module uses, for example
  ``@spec_repo//specs:conn_fault``.
- References do not depend on canonical repository names. The spelling stays valid
  when the SEooC is built as a dependency of another module.
- If a reference does not match a ``test_specs`` entry, the label of the
  ``test_specification`` within its own repository (``//pkg:name``) or of its RST
  file (``//pkg:name.rst``) is tried, unless two specifications of the component
  share it.

The traceability report shows the specification with its goal, focus and a table
of the steps.

What is checked, and what is not
--------------------------------

The build checks the **structure** of the file and the **reference** from the
test. It does not check the content:

- ``:Action:`` and ``:Expected:`` are text. They are neither evaluated nor
  executed, and not compared with the test code or the implementation.
- The steps are not linked to code. Nothing maps a step to a statement or an
  assertion of the test body, and the number of steps is not compared with the
  test.
- A test case references the **whole** specification through one ``test-spec``
  property. A step cannot be referenced on its own, and a test case cannot
  reference several specifications.
- The test result is the only execution evidence: the specification adds no
  assertions of its own.

The review is what ties the specification to the test. The lock records the text
and fails on any change, so that every change of a specification is reviewed
again, see :doc:`test_case_coverage`. Write the steps so that a reviewer can see
them in the test body, for example by following the step order in the test.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` The file has one title, a
  ``Test Goal`` and at least one step with ``:Action:`` and ``:Expected:``.
- :octicon:`check-circle-fill;1em;sd-text-success` The file contains no other
  sections or fields.
- :octicon:`check-circle-fill;1em;sd-text-success` The ``test_specification`` is
  listed in the ``test_specs`` of the unit.
- :octicon:`check-circle-fill;1em;sd-text-success` ``test-spec`` is spelled like
  the entry in ``test_specs``.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Specification format
     - The RST file is malformed. The check runs when the ``test_specification``
       target, or a unit that lists it, is built, and fails the build
       independent of ``maturity``.
   * - Specification reference
     - A ``test-spec`` does not resolve to a ``test_specification`` in the
       ``test_specs`` of the component's units, or two specifications claim the
       same key. It is reported like a missing Given/Then, see
       :doc:`test_case_coverage`.

Rule reference
--------------

- :bzl:obj:`test_specification`
- :bzl:obj:`unit`
