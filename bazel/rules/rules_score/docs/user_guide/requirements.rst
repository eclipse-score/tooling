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

Requirements
============

A requirement states what the dependable element shall do. Requirements form a
chain: every requirement names the requirements it is derived from, and a
version pin on each link tells the child when its parent changed. Design, tests
and safety analysis trace back along this chain.

``rules_score`` keeps requirements as
`TRLC <https://github.com/bmw-software-engineering/trlc>`_ records that follow the
`S-CORE requirements model <https://github.com/eclipse-score/tooling/blob/main/bazel/rules/rules_score/trlc/config/score_requirements_model.rsl>`_
(package ``ScoreReq``), one Bazel target per level.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Design, tests and safety analysis trace to requirements. Without
      structure, needs stay untestable, children go stale when a parent changes
      and the safety level gets lost on the way down.

   .. grid-item-card:: :octicon:`tools;1em` How

      Write TRLC records at three levels and wire one Bazel target per level.
      Each record points to its parents with a versioned ``derived_from``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Bazel catches TRLC errors, outdated version pins and missing ASIL
      coverage. The requirements render as documentation and feed the
      traceability report.

Concept
-------

Three levels
~~~~~~~~~~~~

Requirements are refined from the outside in. The system and component levels
are mandatory; the feature level is optional.

.. uml::
   :align: center

   @startuml
   skinparam shadowing false
   left to right direction
   rectangle "AssumedSystemReq" as ASR
   rectangle "FeatReq" as FEAT
   rectangle "CompReq" as COMP
   rectangle "AoU (received)" as AOU
   FEAT --> ASR : derived_from
   COMP --> FEAT : derived_from
   COMP --> ASR : derived_from
   COMP --> AOU : derived_from
   @enduml

.. list-table::
   :header-rows: 1
   :widths: 18 40 24 18

   * - Type
     - Meaning
     - ``derived_from`` (mandatory)
     - Allocated to
   * - ``AssumedSystemReq`` (mandatory)
     - Need of the user or assumed system towards the SEooC. Too high-level
       for one component.
     - none (root)
     - ``dependable_element``
   * - ``FeatReq`` (optional)
     - Refinement of assumed system requirements. Still needs several
       components working together.
     - ≥ 1 ``AssumedSystemReq``
     - ``dependable_element``
   * - ``CompReq`` (mandatory)
     - Implementable and testable inside exactly one component.
     - ≥ 1 ``FeatReq``, ``AssumedSystemReq`` or received ``AoU``
     - ``component``

A small component can skip the feature level: its ``CompReq`` derive directly from
the ``AssumedSystemReq``. Add ``FeatReq`` when a need spans several components
and one statement of it helps to keep them consistent.

.. _requirements-versioning:

Versioning
~~~~~~~~~~

References are versioned pins, ``[Package.Record@version]``. The ``version`` is
an integer that the author raises on purpose, not a hash of the file:

- **Bump** when the content changes in a way that can affect children, tests or
  safety analysis: the meaning, a value, the ``safety`` level.
- **Do not bump** for spelling, formatting or other edits that leave the meaning
  unchanged.

A version bump makes every pin on the old version stale. The
:ref:`version-pin check <requirements-version-pins>` then fails until each
child is reviewed (impact analysis) and its pin is moved to the new version. A
git hash would change on every edit and force that review for a typo.

Attributes
----------

.. list-table::
   :header-rows: 1
   :widths: 20 22 58

   * - Attribute
     - Required
     - Meaning
   * - ``description``
     - all requirement types
     - The requirement text. Embedded images and diagrams are possible
       (:ref:`details <requirements-images>`).
   * - ``version``
     - all requirement types
     - Integer; raise it on a content change, not for spelling
       (:ref:`details <requirements-versioning>`).
   * - ``safety``
     - ``AssumedSystemReq``, ``FeatReq``, ``CompReq``, ``AoU``
     - ``ScoreReq.Asil``: ``QM``, ``B`` or ``D``.
   * - ``rationale``
     - ``AssumedSystemReq``
     - Why the requirement exists and how it was derived.
   * - ``derived_from``
     - ``FeatReq``, ``CompReq``
     - Versioned parents, see the table above.
   * - ``note``
     - optional
     - Non-normative context.
   * - ``status``
     - frozen to ``valid``
     - Do not set it.

Details
-------

.. steps::

   .. step:: Write the levels

      One TRLC record and one Bazel target per level.
      → :doc:`requirements/levels`

   .. step:: Allocate them

      Hand them to a component or the element through a Bazel attribute.
      → :doc:`requirements/allocation`

   .. step:: Add diagrams

      Embed images and PlantUML in a description.
      → :doc:`requirements/diagrams`

   .. step:: Check them

      TRLC checks, version pins and ASIL coverage.
      → :doc:`requirements/checks`

Further guides
~~~~~~~~~~~~~~

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: Writing good requirements
      :link: requirements/writing
      :link-type: doc

      Wording and choice of level.

   .. grid-item-card:: Edit with VS Code
      :link: requirements/editor
      :link-type: doc

      TRLC language server with Bazel support.

   .. grid-item-card:: From Sphinx-Needs
      :link: requirements/sphinx_needs
      :link-type: doc

      Reuse existing needs.

.. toctree::
   :hidden:
   :maxdepth: 1

   requirements/levels
   requirements/allocation
   requirements/diagrams
   requirements/checks
   requirements/writing
   requirements/editor
   requirements/sphinx_needs

Rule reference
--------------

- :bzl:obj:`assumed_system_requirements`
- :bzl:obj:`feature_requirements`
- :bzl:obj:`component_requirements`
- :bzl:obj:`assumptions_of_use`
- :bzl:obj:`assumed_system_requirements_spn`
- :bzl:obj:`feature_requirements_spn`
- :bzl:obj:`component_requirements_spn`
