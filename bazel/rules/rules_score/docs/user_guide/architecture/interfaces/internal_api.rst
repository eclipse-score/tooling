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

.. _internal-api:

Internal API
============

The internal API documents the interfaces **between components and units inside
the SEooC** that are not part of the public boundary, for example a service one
component provides to a sibling component. Internal interfaces keep units
testable in isolation: a consumer depends on the interface, not on the other
unit.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Units inside a component collaborate through operations that users never
      see. Without a declaration, those operations are unchecked and the
      structure can drift from the behaviour.

   .. grid-item-card:: :octicon:`tools;1em` How

      Declare the interface in the namespace of its owning component, list it
      in ``internal_api`` and bind it to its provider and consumer in the
      static design.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Interfaces in the static design, operations in sequence diagrams and the
      declaration match. Unlike ``public_api``, no failure-mode records are
      generated.

What makes an interface internal
--------------------------------

An interface is **internal API** when the static design declares it *inside* an
element of the SEooC: the ``<<SEooC>>`` itself, a ``<<component>>``, a
``<<unit>>`` or a ``package`` within them. An interface at the top level,
outside the SEooC, is public API. The nesting also forms the UID, so the class
diagram must nest the interface in the same namespaces, see
:ref:`interface-uids`.

.. code-block:: text

    package safety_software_seooc_example <<SEooC>> {
        component component_example <<component>> {
            interface InternalInterface   ' nested: internal API
            ...
        }
    }
    interface SampleLibraryAPI            ' top level: public API

Modeling
--------

.. steps::

   .. step:: Declare it in the static design

      Nest the interface in the component that owns it. The consumer requires
      it with ``-(``, the provider offers it with ``-``.

   .. step:: Declare its methods

      Use the same namespaces as the static design and the notation of
      :doc:`notation`. Operations can be declared in a second *detail file*
      that matches the bodyless interface of the overview by name, element type
      and stereotype; both files are merged into one interface.

   .. step:: List the files in ``internal_api``

      See Bazel below.

.. tab-set::
   :sync-group: internal-api

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../examples/seooc/design/internal_api.puml
         :align: center
         :alt: SEooC example internal API overview

      .. uml:: ../../../examples/seooc/design/internal_api_detail.puml
         :align: center
         :alt: SEooC example internal API detail

   .. tab-item:: internal_api.puml
      :sync: overview

      .. literalinclude:: ../../../examples/seooc/design/internal_api.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: internal_api_detail.puml
      :sync: source

      .. literalinclude:: ../../../examples/seooc/design/internal_api_detail.puml
         :language: text
         :start-at: @startuml

Binding in the static design
~~~~~~~~~~~~~~~~~~~~~~~~~~~~

Here ``unit_1`` requires ``InternalInterface`` and ``unit_2`` provides it:

.. tab-set::
   :sync-group: internal-binding

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../examples/seooc/design/static_design.puml
         :align: center
         :alt: SEooC example static design with the internal interface

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../../examples/seooc/design/static_design.puml
         :language: text
         :start-at: @startuml

Bazel
-----

.. code-block:: starlark

    architectural_design(
        name         = "my_arch",
        internal_api = ["internal_api.puml", "internal_api_detail.puml"],
    )

The parsed output is tracked separately in ``ArchitecturalDesignInfo.internal_api``
for downstream validation.

Calls in sequence diagrams
--------------------------

A call between two elements of the SEooC names a method of an interface that the
caller requires and the callee provides. How to draw it is described in
:ref:`sequence-calls`.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` The interface is declared
  inside a component, unit or the SEooC in the static design.
- :octicon:`check-circle-fill;1em;sd-text-success` One element provides it
  (``-``), at least one requires it (``-(``).
- :octicon:`check-circle-fill;1em;sd-text-success` The class diagram nests it in
  the same namespaces.
- :octicon:`check-circle-fill;1em;sd-text-success` Every method is called in at
  least one sequence diagram.

.. _internal-api-checks:

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Static design and internal API
     - An interface nested in the SEooC, a component, a unit or a package of the
       static design is not declared in the internal API. Names match exactly
       and case-sensitively, including the parent qualifier. Interfaces at the
       root level are public API and ignored here.
   * - Method name
     - A call between two elements names a method that is not declared on an
       interface shared by both ends.
   * - Consumer and provider role
     - The caller does not require, or the callee does not provide, the
       interface that declares the called method.
   * - Interface coverage
     - A method declared in the internal API is not called in any sequence
       diagram.

Only synchronous (``->``) and asynchronous (``->>``) calls are checked. Calls
from an actor or to an ``<<external>>`` participant are skipped. Method names are
compared by the text before ``(``. See the
:doc:`internal API validator <../../../development/validator_specs/component_internal_api>`
and the
:doc:`sequence validator <../../../development/validator_specs/sequence_internal_api>`.

Rule reference
--------------

- :bzl:obj:`architectural_design`
