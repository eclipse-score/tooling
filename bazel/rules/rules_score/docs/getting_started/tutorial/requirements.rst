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

Step 1 — Requirements
======================

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`pencil;1em` What we do

      Write TRLC requirements, refined level by level, with one Bazel target
      per level. Component requirements are mandatory.

   .. grid-item-card:: :octicon:`light-bulb;1em` Why do we do it

      Requirements state what the element must do, in pieces small enough to
      implement and test. Design, tests and safety measures trace to them.

   .. grid-item-card:: :octicon:`verified;1em` What does it solve?

      Untestable needs, children that go stale when a parent changes, a safety
      level lost while refining. Version pins and ASIL coverage fail
      ``bazel test`` of the element; TRLC errors fail ``bazel test`` of
      their requirements target.

**Assumed system** and **feature** requirements are optional: use either, both
or neither, depending on what you are given. **Component requirements** are
always required: tests and safety measures trace to them. This example uses all
three levels.

.. tab-set::

   .. tab-item:: Assumed system

      The surrounding system sets the context:

      .. literalinclude:: ../../examples/minimal/requirements/asr.trlc
         :language: trlc
         :lines: 14-

   .. tab-item:: Feature

      ``derived_from`` connects each feature to its versioned parent:

      .. literalinclude:: ../../examples/minimal/requirements/feature_requirements.trlc
         :language: trlc
         :lines: 14-

   .. tab-item:: Component

      Each component requirement is implementable and testable in one
      component. It derives from the level above:

      .. literalinclude:: ../../examples/minimal/requirements/component_requirements.trlc
         :language: trlc
         :lines: 14-

   .. tab-item:: BUILD

      Each target depends on the level it derives from:

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: requirements
         :end-before: # tutorial: architecture

Validate the requirements:

.. code-block:: shell

   bazel test //:assumed_system_requirements \
              //:feature_requirements \
              //:component_requirements

.. hint::

   **Versions, ASIL, several parents, received AoUs?** The
   :doc:`requirements guide <../../user_guide/requirements>` covers the full
   traceability chain.

.. button-ref:: architecture
   :ref-type: doc
   :color: primary

   Next: architecture
