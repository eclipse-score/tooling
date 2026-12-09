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

Step 4 — Verification
=====================

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`pencil;1em` What we do

      Tag GoogleTest cases with the requirements they cover, attach them to the
      ``unit`` and commit the coverage lock.

   .. grid-item-card:: :octicon:`light-bulb;1em` Why do we do it

      It shows that each component requirement is tested. The lock is the
      reviewed claim that these tests cover these requirements.

   .. grid-item-card:: :octicon:`verified;1em` What does it solve?

      Requirements without a test; tests dropped or changed behind the claim.
      ``bazel test //:my_element`` fails on an untraced requirement, the build on
      drift from the lock.

The example also records Given, When and Then next to the test.

.. tab-set::

   .. tab-item:: C++

      .. literalinclude:: ../../examples/minimal/src/my_unit_test.cpp
         :language: cpp
         :lines: 14-

   .. tab-item:: BUILD

      The ``unit`` from step 3 lists the test in ``tests``:

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: test
         :end-before: # tutorial: unit

   .. tab-item:: Coverage lock

      The committed ``test_case_coverage.lock.yaml`` states which test cases
      cover each requirement. Generate it from the test results:

      .. code-block:: shell

         bazel run //:MyComponent.update

      .. literalinclude:: ../../examples/minimal/test_case_coverage.lock.yaml
         :language: yaml
         :start-at: schema_version
         :end-before: - id: MinimalExample.COMP_002

``lobster-tracing`` names the covered requirement IDs. Test properties describe
the initial state, action and expected result. Review and commit the lock: it is
the coverage claim, and ``bazel test`` fails when tests drift from it.

.. dropdown:: What runs where?

   * ``bazel test //:my_unit_test`` runs the GoogleTest case.
   * ``bazel test //:MyUnit`` checks unit design against implementation.
   * ``bazel test //:my_element`` checks element traceability and the coverage
     lock; it does not run the unit verdict.

.. hint::

   **Test naming, formal test specifications, drift handling?** The
   :doc:`verification guide <../../user_guide/verification>` covers them.

.. button-ref:: safety_analysis
   :ref-type: doc
   :color: primary

   Next: safety analysis
