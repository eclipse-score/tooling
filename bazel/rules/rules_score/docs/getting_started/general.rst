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

Concepts
========

What is a Dependable Element?
-----------------------------

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`alert;1em` The problem

      Reusable safety software needs evidence: requirements, design, tests and
      safety analysis. Kept in separate documents and tools, they drift apart
      and nobody can tell whether the evidence still matches the code.

   .. grid-item-card:: :octicon:`package;1em` The solution

      A :ref:`dependable_element <rule-dependable-element>` bundles every work
      product of one *Safety Element out of Context* (SEooC, ISO 26262) as Bazel
      targets and checks that they fit together.

   .. grid-item-card:: :octicon:`verified;1em` The result

      ``bazel build //:my_element_doc`` produces the documentation and
      traceability report.
      ``bazel test`` shows the evidence is complete and consistent.

.. hint::

   **Built without a project.** A SEooC cannot know its integrator. Assumptions
   about the surrounding system become
   :ref:`assumed system requirements <rule-assumed-system-req>`; what it cannot
   guarantee itself goes to the integrator as
   :doc:`Assumptions of Use <../user_guide/assumptions_of_use>`.

The Evidence Chain
------------------

Every work product is a Bazel target, and Bazel checks every link between them.
Each card is a step of the :doc:`tutorial <tutorial/index>`.

.. grid:: 1 2 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`checklist;1em` 1 · Requirements
      :link: tutorial/requirements
      :link-type: doc

      What the element must do, from system assumptions down to components.

      .. card-footer::

         :octicon:`check;1em` Each requirement traces to a version-pinned parent.

   .. grid-item-card:: :octicon:`workflow;1em` 2 · Architecture
      :link: tutorial/architecture
      :link-type: doc

      Structure and public API as PlantUML diagrams.

      .. card-footer::

         :octicon:`check;1em` Bazel targets match the diagrams.

   .. grid-item-card:: :octicon:`code;1em` 3 · Unit design
      :link: tutorial/unit_design
      :link-type: doc

      A class diagram and the C++ it describes.

      .. card-footer::

         :octicon:`check;1em` Code matches design; dependencies stay in certified
         scope.

   .. grid-item-card:: :octicon:`beaker;1em` 4 · Verification
      :link: tutorial/validation
      :link-type: doc

      Unit tests tagged with the requirements they cover.

      .. card-footer::

         :octicon:`check;1em` Every requirement is implemented and tested.

   .. grid-item-card:: :octicon:`shield-check;1em` 5 · Safety analysis
      :link: tutorial/safety_analysis
      :link-type: doc

      Failure modes, fault trees and root cause assessments.

      .. card-footer::

         :octicon:`check;1em` Every public method and root cause is covered.

   .. grid-item-card:: :octicon:`package;1em` 6 · Build
      :link: tutorial/build
      :link-type: doc

      The ``dependable_element`` bundles all of the above.

      .. card-footer::

         :octicon:`check;1em` Integrity level, scope and traceability pass.

.. dropdown:: What you write, and the rule for it

   .. list-table::
      :header-rows: 1
      :widths: 30 20 50

      * - Work product
        - Files
        - Rule
      * - Assumed system and feature requirements (optional)
        - ``.trlc``
        - :ref:`assumed_system_requirements <rule-assumed-system-req>`,
          :ref:`feature_requirements <rule-feature-requirements>`
      * - Component requirements (always)
        - ``.trlc``
        - :ref:`component_requirements <rule-component-requirements>`
      * - Assumptions of Use
        - ``.trlc``
        - :ref:`assumptions_of_use <rule-assumptions-of-use>`
      * - Architectural design
        - ``.puml``
        - :ref:`architectural_design <rule-architectural-design>`
      * - Units and components
        - C++, ``.puml``
        - :ref:`unit_design <rule-unit-design>`, :ref:`unit <rule-unit>`,
          :ref:`component <rule-component>`
      * - Dependability analysis
        - ``.trlc``, ``.puml``
        - :ref:`failure_modes <rule-failure-modes>`,
          :ref:`fault_trees <rule-fault-trees>` (deprecated),
          :ref:`safety_analysis <rule-safety-analysis>`,
          :ref:`dependability_analysis <rule-dependability-analysis>`

What You Get
------------

.. code-block:: shell

   bazel build //:my_element_doc   # docs and traceability report
   bazel test  //:my_element       # pass, or a finding

- **Documentation site**: requirements, diagrams, safety analysis and test
  coverage in one HTML site.
- **Traceability report**: requirement → design → code → test, generated, never
  hand-maintained.
- **Pass or fail**: a missing test, a diagram that no longer matches the targets
  or an unassessed root cause fails ``bazel build`` or ``bazel test``.

Why Bazel
---------

- **Files are targets.** Requirements, diagrams, code and analysis are ordinary
  build inputs; the next build picks up every change.
- **Checks are actions.** A consistency check runs like a compile step:
  incremental, cached, remotely executable. Changing one requirement re-runs
  only the checks that read it.
- **Declared, not discovered.** An element only sees the targets it lists, so
  nothing enters the evidence by accident.

Checked Automatically
---------------------

:doc:`../reference/checks` lists what runs at build and what at test time. While
you are still writing, ``maturity = "development"`` downgrades selected findings
to warnings, see :doc:`../user_guide/maturity_and_findings`. Rule attributes are
in the :doc:`../reference/index`.
