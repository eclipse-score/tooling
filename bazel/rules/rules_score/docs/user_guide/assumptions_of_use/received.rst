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

Received AoUs
=============

An element receives all AoUs of every dependency in ``deps``. The integrating
project therefore sees every condition it must satisfy, including those from
transitive dependencies. For the overview see :doc:`../assumptions_of_use`; for
the other direction see :doc:`own`.

.. _aou-forwarding-chain:

Forwarding
----------

Automatic forwarding (own AoUs)
   All AoUs that the element's safety analyses list in ``safety_measures`` are
   forwarded to every element that lists it in ``deps``. No configuration is
   needed.

Chain-forwarding (received AoUs)
   An element can pass received AoUs further by providing an ``aou_forwarding``
   YAML file. Each entry requires a justification that explains *why* the AoU is
   forwarded instead of handled locally:

   .. literalinclude:: ../../examples/seooc/aou_forwarding.yaml
      :language: yaml
      :caption: examples/seooc/aou_forwarding.yaml
      :start-at: forwarded_aous:

   ``aou_id`` carries the version of the received AoU (``Package.Name@version``),
   so a justification is reviewed again when the AoU changes. An unknown ID, a
   mismatching version or a duplicate entry fails the build.

Handling
--------

Every received AoU appears in the "Received AoUs" tier of the traceability
report. An AoU arriving along several paths appears once; if the paths carry
different definitions, the build fails. Each received AoU must be covered in at
least one of three ways:

.. uml:: ../../_assets/aou_received_handling.puml
   :align: center
   :alt: A received AoU is handled locally, reviewed manually or forwarded

.. list-table::
   :header-rows: 1
   :widths: 24 46 30

   * - Option
     - Use when
     - Report coverage
   * - :ref:`Handle locally <aou-handle-compreq>`
     - The element implements the condition itself. A ``CompReq`` names the AoU
       in ``derived_from``.
     - Component Requirements
   * - :ref:`Review manually <aou-handle-manual>`
     - The condition is checked by a documented review. A ``manual_analysis``
       target references the AoU.
     - Manual Analysis
   * - :ref:`Forward further <aou-forwarding-chain>`
     - The element cannot decide. The AoU goes to its own dependees, with a
       justification in ``aou_forwarding``.
     - Forwarded AoUs

If a received AoU is neither handled, reviewed nor forwarded, the ``bazel test``
traceability check fails. One element can combine all of this: receive AoUs,
handle some, forward the rest and add its own.

.. _aou-handle-compreq:

Handling with a component requirement
-------------------------------------

Add a versioned reference to the AoU (``Package.RecordName@version``) to the
``derived_from`` field of the ``CompReq`` that implements it. The field is
shared with ``FeatReq`` and ``AssumedSystemReq`` references. For the reference
to resolve:

1. ``import`` the AoU's package, as for any TRLC cross-reference.
2. List the ``assumptions_of_use`` target that originally defined the record in
   the ``deps`` of the ``component_requirements`` target. It provides
   ``TrlcProviderInfo`` and can be listed directly.

.. tab-set::
   :sync-group: received-aou

   .. tab-item:: TRLC
      :sync: trlc

      .. literalinclude:: ../../examples/integrator/docs/requirements/component_requirements.trlc
         :language: trlc
         :caption: examples/integrator/docs/requirements/component_requirements.trlc
         :start-at: package
         :end-before: ScoreReq.CompReq COMP_INT_002

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/integrator/docs/requirements/BUILD.txt
         :language: starlark
         :caption: examples/integrator/docs/requirements/BUILD
         :start-at: component_requirements(
         :end-at: )

The reference is a real TRLC reference: the parser rejects a typo or an AoU
whose ``assumptions_of_use`` target is missing from ``deps`` at build time. The
resulting LOBSTER item is traced like any other requirement.

.. _aou-handle-manual:

Handling with a manual analysis
-------------------------------

Reference the received AoU in the ``requirements`` list of the review and add
the review target to ``dependable_element.manual_analysis``. The dependency's AoU
records are already in the "Received AoUs" report level; do not copy them into
component requirements.

.. tab-set::
   :sync-group: manual-aou

   .. tab-item:: analysis.yaml
      :sync: yaml

      .. literalinclude:: ../../examples/seooc/manual_analysis/received_input_pointer/analysis.yaml
         :language: yaml
         :caption: examples/seooc/manual_analysis/received_input_pointer/analysis.yaml
         :start-at: requirements:
         :end-before: steps:

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/seooc/BUILD.txt
         :language: starlark
         :caption: examples/seooc/BUILD
         :start-at: dependable_element(
         :emphasize-lines: 7,15-17,29

Put the original AoU source, the implementation and the relevant configuration
in the review contexts, so that changes invalidate its lock. LOBSTER coverage
only establishes the reference, not a current verification result. ``bazel test``
of the ``manual_analysis`` target checks the lock and the recorded assertions;
it does not verify that users of the element fulfilled its own AoUs.

Rule reference
--------------

- :bzl:obj:`dependable_element`
