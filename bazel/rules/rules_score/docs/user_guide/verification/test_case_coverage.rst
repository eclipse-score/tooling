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

.. _stating-coverage-for-test-cases:

Test Case Coverage
==================

Coverage is declared through a committed ``test_case_coverage.lock.yaml`` file
that lists, per requirement, every test case (uid + given/when/then, or its
semi-formal test specification) that covers it. Committing the file is stating the
coverage claim.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A requirement with one test is not necessarily covered. The lock makes the
      claim explicit and reviewable: these test cases, with this text, cover
      this requirement.

   .. grid-item-card:: :octicon:`tools;1em` How

      Set ``test_case_coverage_lock`` on the ``component``, generate the file
      with ``bazel run …update`` and commit it after reviewing the diff.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Any drift of tests, descriptions or specifications fails the component
      test until the lock is refreshed and committed again.

What a test case needs
----------------------

Every test case in the lock needs a Given and a Then, set through properties or
derived from the test name, or a resolvable ``test-spec``. The When is optional
and is stored as an empty string when absent. A test case without a Given or a
Then and without a ``test-spec`` is reported as an error. With
``maturity = "release"`` on the ``component`` the error fails the
build, with ``"development"`` it is downgraded to a warning. See
:doc:`writing_tests` and :doc:`test_specifications`.

Wiring in Bazel
---------------

Link the yaml file to the ``component`` macro with the
``test_case_coverage_lock`` attribute:

.. code-block:: starlark

   component(
       name = "my_component",
       requirements = [":my_component_requirements"],
       components  = [":unit_a", ":unit_b"],
       test_case_coverage_lock = "test_case_coverage.lock.yaml",
   )

Keeping the lock in sync
------------------------

Two complementary workflows keep the lock file in sync:

- ``bazel run …update`` reads the current test results and **rewrites**
  ``test_case_coverage.lock.yaml`` in the source tree.
- ``bazel test //…`` recomputes the coverage from the same test results in a
  build action and the component test **compares** it against the committed
  lock. Any drift (new test, removed test, changed GWT text or test
  specification, version bump) fails the component test until the lock is
  refreshed and re-committed. ``bazel test`` of a ``dependable_element`` alone
  does not report it.

.. warning::

   Review the diff of the lock before you commit it. Committing the lock is the
   approval of the coverage: the build only checks that the lock is unchanged,
   not that the listed test cases are adequate. A refreshed lock that is
   committed unreviewed approves any change of tests, descriptions or
   specifications.

The lock file
-------------

For example, the SEooC example's lock records three tests covering one component
requirement. ``GetNumberRepeatedly`` references a semi-formal test specification, so
its entry holds a ``spec`` instead of ``given``/``when``/``then``:

.. literalinclude:: ../../examples/seooc/test_case_coverage.lock.yaml
   :language: yaml
   :start-at: schema_version
   :end-before: - id: SampleComponent.REQ_COMP_002

When a ``dependable_element`` report is built, this claim is rendered on its
**Test Case Coverage** page at
``<dependable-element>_index/traceability_report/test_case_coverage.html``.
Each requirement entry shows its coverage status and the GWT text or test
specification, with links to the individual traced test cases. The page of a
``component`` with ``test_case_coverage_lock`` has a card linking to this page.

For the lock file fields, the update workflow and the test specification lookup,
see :doc:`../../reference/tools/test_case_coverage`.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` ``test_case_coverage_lock`` is
  set on the component.
- :octicon:`check-circle-fill;1em;sd-text-success` The lock was refreshed with
  ``.update`` after every change of a test, its description or a requirement
  version.
- :octicon:`check-circle-fill;1em;sd-text-success` The diff of the lock was
  reviewed before it was committed.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Lock drift
     - The coverage recomputed from the test results differs from the committed
       lock: a test was added or removed, its Given/When/Then or specification
       changed, or a requirement version was bumped.
   * - Given/Then presence
     - A test case in the lock has no Given or no Then and no resolvable
       ``test-spec``.

Both checks run as a build action per component. They fail the build in
``release`` maturity and warn in ``development``, see
:doc:`../maturity_and_findings`.

Rule reference
--------------

- :bzl:obj:`component`
- :bzl:obj:`dependable_element`
