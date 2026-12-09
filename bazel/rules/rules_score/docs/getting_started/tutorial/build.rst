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


Step 6 — Build
==============

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`pencil;1em` What we do

      Build the element, open the generated site and run ``bazel test //...``.

   .. grid-item-card:: :octicon:`light-bulb;1em` Why do we do it

      The deliverable is evidence. One run produces the documentation, the
      traceability report and every verdict.

   .. grid-item-card:: :octicon:`verified;1em` What does it solve?

      Evidence assembled by hand that is stale on release day. All checks of
      steps 1–5 run together; green in ``release`` means complete and
      consistent.

From the example directory, build the element. This generates the documentation
and the traceability report:

.. code-block:: shell

   bazel build //:my_element_doc

View the result:

.. tab-set::

   .. tab-item:: Local server

      Preview the documentation with a local server:

      .. code-block:: shell

         bazel run //:my_element.serve

   .. tab-item:: Static files

      Open the generated site in a browser:

      .. code-block:: text

         bazel-bin/my_element_doc/html/index.html

Now run every check, including requirement checks, the unit verdict, the safety
analysis and the traceability gates:

.. code-block:: shell

   bazel test //...

Everything passes in the default ``release`` maturity, the strictest mode. That
is the state to reach before certification.

Work in progress
----------------

While you are still writing, ``maturity = "development"`` downgrades selected
findings so the rest still builds. For example, remove the
``test_case_coverage_lock`` from ``MyComponent``: ``bazel test //:my_element``
then fails in ``release`` with ``missing reference to Test Case Coverage``,
because the component requirements lost their test coverage. With
``maturity = "development"`` on the element the same finding no longer fails
the test:

.. code-block:: starlark

   dependable_element(
       name = "my_element",
       maturity = "development",
       # ...
   )

Maturity acts per target and is never inherited. ``architectural_design``,
``unit``, ``component``, ``safety_analysis`` and ``dependable_element`` take
their own ``maturity``; each downgrades only the findings of that target. A
``release`` element rejects ``development`` units. Malformed input still fails.

.. hint::

   **Which finding is downgraded where?** See
   :doc:`../../user_guide/maturity_and_findings`. Switch back to ``release``
   before certification.

.. button-ref:: ../examples
   :ref-type: doc
   :color: primary

   Explore more examples
