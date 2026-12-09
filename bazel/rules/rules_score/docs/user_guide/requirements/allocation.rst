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

Allocation to Architectural Elements
====================================

Requirements are allocated to the architectural element that realises them.
The allocation is implicit: a requirement record carries no attribute naming its
architectural element (no ``satisfied_by``). Instead, the Bazel target of the
element lists the requirements target in its ``requirements`` attribute, and
every record of that target belongs to the element.

.. list-table::
   :header-rows: 1
   :widths: 30 30 40

   * - Requirement
     - Allocated to
     - Through
   * - ``CompReq``
     - Exactly one ``component``
     - ``component.requirements``
   * - ``FeatReq``, ``AssumedSystemReq``
     - The ``dependable_element``
     - ``dependable_element.requirements``

The architecture is therefore the single place that holds the allocation: moving
a requirement to another component means moving its record to that component's
requirements target, with no edit of the record itself.

Component requirements
----------------------

A component requirement belongs to exactly one component, so one
``component_requirements`` target (one file set) per component:

.. code-block:: starlark

   component(
       name = "MyComponent",
       components = [":MyUnit"],
       requirements = [":component_requirements"],
   )

``component.requirements`` may also list a ``feature_requirements`` or
``assumed_system_requirements`` target so that ``derived_from`` resolves. Only
``component_requirements`` are rendered in the component's documentation. The
minimal example lists both its component and its feature requirements.

Feature and assumed system requirements
---------------------------------------

These span components. They are allocated to the ``dependable_element`` through
its ``requirements`` attribute:

.. literalinclude:: ../../examples/minimal/BUILD
   :language: starlark
   :start-at: dependable_element(
   :end-at: )

Traceability from a ``FeatReq`` to the implementing components runs through the
``CompReq`` that derive from it: ``FeatReq → CompReq → component``.

Rule reference
--------------

- :bzl:obj:`component`
- :bzl:obj:`dependable_element`
