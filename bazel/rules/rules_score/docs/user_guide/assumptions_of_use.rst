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

Assumptions of Use
===================

An *Assumption of Use* (AoU) is a condition the *integrating project* must
satisfy to use the safety related functionality of a SEooC.

A SEooC is built without knowing the system around it, so its design rests on
assumptions. AoUs make them explicit and hand them to the integrator. In the
other direction, the AoUs of the elements you depend on become obligations of
your element.

AoUs arise in two ways:

- **Design:** requirements and architecture rely on conditions the element
  cannot enforce, such as valid inputs, timing or the execution environment.
- **Safety analysis:** a fault tree has a root cause the element cannot prevent
  itself. The AoU moves the obligation to the integrator.

Either way, an own AoU is tied to a root cause: a design assumption is
analyzed as the root cause that arises when it is violated.

.. uml:: ../_assets/aou_root_cause_gap.puml
   :align: center
   :alt: A root cause the element cannot prevent becomes an AoU for the integrator

.. uml:: ../_assets/aou_tracing.puml
   :align: center
   :alt: AoU trace from root cause through dependencies to the integrator

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A SEooC does not know its project. What it cannot guarantee itself must
      reach the integrator, across all dependency layers, without getting lost.

   .. grid-item-card:: :octicon:`tools;1em` How

      Write ``AoU`` TRLC records, bundle them in an ``assumptions_of_use``
      target and cite them as ``measures`` of root cause assessments. Dependents
      receive them automatically and handle, review or forward each one.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every own AoU is tied to a root cause and every received AoU has an
      owner. A received AoU that is neither handled, reviewed nor forwarded
      fails the traceability test.

Own and received AoUs
---------------------

.. uml:: ../_assets/aou_own_and_received.puml
   :align: center
   :alt: Own AoUs go to dependees, received AoUs come from dependencies

.. list-table::
   :header-rows: 1
   :widths: 20 40 40

   * -
     - Own AoU
     - Received AoU
   * - Defined by
     - This element, in an ``assumptions_of_use`` target.
     - A dependency listed in ``deps``.
   * - Goes to
     - Every element that lists this element in ``deps``, automatically.
     - This element, which must cover it.
   * - Closed by
     - A ``RootCauseAssessment`` that lists it in ``measures``.
     - A ``CompReq``, a ``manual_analysis`` or ``aou_forwarding``.

.. grid:: 1 1 2 2
   :gutter: 3

   .. grid-item-card:: Own AoUs
      :link: assumptions_of_use/own
      :link-type: doc

      Define AoUs, close root causes with them and expose them to dependees.

   .. grid-item-card:: Received AoUs
      :link: assumptions_of_use/received
      :link-type: doc

      Handle, review or forward the AoUs of dependencies.

.. toctree::
   :hidden:
   :maxdepth: 1

   assumptions_of_use/own
   assumptions_of_use/received

Example: three-level chain
--------------------------

The working code lives in ``examples/some_other_library``, ``examples/seooc``
and ``examples/integrator``. The BUILD tab in :ref:`aou-handle-manual` shows
the middle element's chain-forwarding, manual-analysis and ``deps`` wiring.

::

    other_seooc                     → defines AoUs: OtherLibrary.TimingConstraint,
                                                    OtherLibrary.SpaceConstraint,
                                                    OtherLibrary.ValidInputPointer
        ↑ (deps)
    safety_software_seooc_example   → defines own AoU: SampleType.SampleAoU (auto-forwarded)
                                    → handles received SpaceConstraint locally via derived_from
                                    → reviews received ValidInputPointer with manual analysis
                                    → chain-forwards received TimingConstraint via aou_forwarding.yaml
        ↑ (deps)
    integrator_seooc                → receives SampleType.SampleAoU (auto-forwarded)
                                       and OtherLibrary.TimingConstraint (chain-forwarded)
                                    → also depends on other_seooc directly, so all three of its AoUs
                                       arrive; TimingConstraint is merged into one received AoU
                                    → handles SampleAoU, SpaceConstraint and ValidInputPointer
                                       locally via derived_from
                                    → reviews TimingConstraint with manual analysis

Rule reference
--------------

- :bzl:obj:`assumptions_of_use`
- :bzl:obj:`dependable_element`
