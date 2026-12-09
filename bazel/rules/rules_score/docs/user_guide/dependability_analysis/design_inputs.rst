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

Analysis and Design
===================

The safety analysis does not stand beside the design; it reads it. The
:doc:`architectural design <../architectural_design>` supplies the entry points,
the architecture and the :doc:`unit design <../unit_design>` show where causes
can arise, and the measures flow back into the design as requirements. This
page shows how to use each part. For the concepts see
:doc:`../dependability_analysis`.

Entry points: the public API
----------------------------

The analysis is done once per SEooC, at its boundary. Every method and free
function of the ``public_api`` class diagrams yields one ``ApiMethod`` record,
and a ``FailureMode`` must refer to it from ``interface``, see
:ref:`api-method-records`. A method added to the public API is therefore
visible to the analysis and fails it until a failure mode covers it.

The internal API creates no records. Failures of an internal interface are not
analysed on their own; they appear as causes in the fault trees of the public
methods they serve.

Components and units are no analysis scope of their own: there is one
``dependability_analysis`` for the element, not one per component. They are the
places where causes are located and where measures are allocated.

Finding causes in the design
----------------------------

For each failure mode, walk the design from the public method inwards and ask
what could produce the failure there. The answers are the nodes of the
:doc:`fault tree <fault_trees>`.

.. list-table::
   :header-rows: 1
   :widths: 24 38 38

   * - Look at
     - Ask
     - Typical cause
   * - :doc:`Static design <../architecture/static_design>`
     - Which components and units does the call pass through? Which interfaces
       connect them?
     - A unit or an interface along the path fails. Name the unit in the
       ``$RootCause`` title; share a tree between failure modes with
       ``$TransferInGate``.
   * - :doc:`Dynamic design <../architecture/dynamic_design>`
     - Which steps does the scenario of the method consist of? Can a call, a
       callback or a reply be lost, late or wrong?
     - A step of the sequence breaks the guideword of the failure mode.
   * - :doc:`Internal API <../architecture/interfaces/internal_api>`
     - What do callers of an internal method get when it fails or is used
       out of order?
     - A violated precondition or an unhandled error result.
   * - :doc:`Unit design <../unit_design/internals>`
     - Who owns and constructs the objects? Which state outlives a call?
     - Stale state, wrong lifetime or ownership.
   * - Environment
     - Which conditions does the SEooC rely on without enforcing them?
     - Invalid input, wrong configuration or timing of the integrator. The
       measure is an ``AoU``.

A component or unit boundary that lets a failure be argued about and a measure
be placed at a single element makes this walk short; see
:doc:`../architecture/decomposition`.

Closing causes in the design
----------------------------

Each root cause is closed by a :doc:`root cause assessment
<root_cause_assessment>`. The measures return into the design:

.. list-table::
   :header-rows: 1
   :widths: 20 40 40

   * - Measure
     - Lands in
     - Verified by
   * - ``CompReq``
     - A component, through its ``component_requirements`` target, see
       :doc:`../requirements/allocation`. The unit that implements it has a
       design and an implementation.
     - Unit and integration tests traced to the requirement,
       :doc:`../verification`.
   * - ``AoU``
     - The integrator, who receives it with the element,
       :doc:`../assumptions_of_use`.
     - The integrator's analysis of the received AoU.
   * - None, with ``rationale``
     - A property of the design.
     - A reviewer. Cite the design property, for example that the component runs
       synchronously in the thread of its caller.

Changes in the design
---------------------

The analysis follows the design, so a design change reaches it:

.. list-table::
   :header-rows: 1
   :widths: 40 60

   * - Design change
     - Effect on the analysis
   * - A public method is added.
     - The traceability test reports it until a ``FailureMode`` refers to it.
   * - A public method is removed or renamed.
     - Its ``ApiMethod`` record disappears; ``FailureMode.interface`` no longer
       resolves and TRLC reports the broken reference.
   * - A unit or a sequence changes.
     - Nothing is reported. Review the fault trees whose causes name it.
   * - A ``CompReq`` or ``AoU`` used as measure is changed.
     - The traceability report flags the assessment whose pinned version
       differs, prompting a new review.

Whether a changed unit or sequence invalidates a root cause is the reviewer's
judgment; no tool checks it.
