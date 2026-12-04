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

Step 4 — Validation
=====================

Test targets can be defined on different architectural levels. They are attached to ``unit``, ``component``, and
``dependable_element`` via the ``tests`` attribute. On  ``component`` and ``dependable_element`` level, the test
should focus more on integration and system testing, while on ``unit`` level, the test should focus on unit testing.


``rules_score`` does not require a separate test specification document.
Instead, test intent is captured as a **Given-When-Then** description right
next to the code as record properties in the test name/body itself. The specification will
then be rendered in the traceability report, together with the test results and coverage information.
For more complex scenarios, a test can reference a formal test specification in RST
instead (see `Optional: Formal Test Specification`_).

src/my_unit_test.cpp
----------------------

.. literalinclude:: ../../examples/minimal/src/my_unit_test.cpp
   :language: cpp
   :lines: 14-

Each ``RecordProperty("lobster-tracing", "...")`` call names the requirement
identifiers covered by that test case, separated by commas. The optional ``given``/``when``/``then``
properties capture the Given-When-Then specification for that test case:

* ``given`` — the initial state or precondition
* ``when`` — the action or event under test
* ``then`` — the expected outcome

They are picked up the same way as ``lobster-tracing`` — as plain
``RecordProperty`` calls — and are rendered alongside the test result in the
traceability report. Test cases without them are still traced, but show up
without a Given-When-Then specification.

Instead of the properties, a test can be named
``[<Prefix>_]Given<X>[_When<Y>]_(Expect|Then)<Z>`` so that its name provides the
specification. See :doc:`../../user_guide/validation` for the rules.

BUILD
------

.. code-block:: starlark

   cc_test(
       name = "my_unit_test",
       srcs = ["src/my_unit_test.cpp"],
       deps = [
           ":my_unit_lib",
           "@googletest//:gtest_main",
       ],
   )

   unit(
       name = "MyUnit",
       implementation = [":my_unit_lib"],
       scope = ["//:my_unit_lib"],
       unit_design = [":MyUnit_design"],
       tests = [":my_unit_test"],
   )

Run the tests with:

.. code-block:: bash

   bazel test //:my_unit_test

Optional: Formal Test Specification
-----------------------------------

When Given-When-Then is too short to describe a test, write the specification as an
RST file with the sections ``Test Goal``, ``Test Focus`` (optional) and ``Test Steps``.
Each step has the fields ``:Precondition:`` (optional), ``:Action:`` and ``:Expected:``:

.. code-block:: rst

   Read operation returns a stable value
   =====================================

   Test Goal
   ---------
   Show that the read operation returns the expected value, independent of how
   often and through which kind of reference it is called.

   Test Focus
   ----------
   - repeated reads through mutable and const references

   Test Steps
   ----------

   Step 1: First read
   ~~~~~~~~~~~~~~~~~~
   :Precondition: A default-constructed ``Foo`` instance exists.
   :Action: Call ``GetNumber`` once.
   :Expected: The returned value is 42.

Declare it with ``test_specification``, list it in the unit's ``test_specs`` and
reference its label from the test instead of ``given``/``when``/``then``:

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

.. code-block:: cpp

   TEST(Foo, GetNumberRepeatedly) {
       ::testing::Test::RecordProperty("lobster-tracing",
                                       "SampleComponent.REQ_COMP_001");
       ::testing::Test::RecordProperty("test-spec", "//unit_1:get_number_spec");
       ...
   }

``bazel build`` checks the RST format; see :doc:`../../user_guide/validation` for all rules.

→ Full guide: :doc:`../../user_guide/validation`
