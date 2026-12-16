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

Modeled and Implemented Unit
============================

A unit exists twice: as PlantUML diagrams (the **modeled unit**) and as C++ code
(the **implemented unit**). You author both, and the build **checks that the
code keeps what the design states**. This page shows how to author both sides
and how to wire them in Bazel.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      The diagrams state what the unit is meant to be, the code is what is
      built and tested. Only a check between them keeps the diagrams usable as
      evidence.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw the classes in a class diagram, implement them in C++ with the same
      names, and wire diagram and code with a ``unit_design`` and a ``unit``
      target.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A class, member or relationship in the design that is missing in the code
      fails ``bazel test`` with a message naming the element.

.. _unit-design-modeling-steps:

Modeling the unit
-----------------

Write the unit down twice, once per side. The examples are taken from
``examples/seooc``: ``unit_1`` implements a class ``Foo``, and ``unit_2``
implements a class ``Bar`` that composes ``unit_1::Foo``.

.. steps::

   .. step:: Draw the class diagram

      One class per modeled class, in the namespace of the code. See
      :doc:`class_diagrams`.

   .. step:: Implement the unit

      Write the C++ declarations that the diagram documents. ``// trace:``
      comments tie each symbol to a requirement.

   .. step:: Wire it in Bazel

      Collect the diagrams in a ``unit_design`` and reference it from the
      ``unit`` next to the implementation and tests.

   .. step:: Test

      ``bazel test`` compares the diagrams with the implementation and reports
      every difference.

The same unit, once per side. Names and namespaces carry the match:

.. tab-set::
   :sync-group: unit-modeled-implemented

   .. tab-item:: PlantUML (modeled)
      :sync: modeled

      .. uml:: ../../examples/seooc/unit_1/docs/unit_1_class_diagram.puml
         :align: center
         :alt: unit_1 class diagram

      .. literalinclude:: ../../examples/seooc/unit_1/docs/unit_1_class_diagram.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: foo.h (implemented)
      :sync: header

      .. literalinclude:: ../../examples/seooc/unit_1/foo.h
         :language: cpp
         :start-at: #ifndef FOO_H

   .. tab-item:: foo.cpp (implemented)
      :sync: implementation

      .. literalinclude:: ../../examples/seooc/unit_1/foo.cpp
         :language: cpp
         :start-at: #include "unit_1/foo.h"

How a modeled element is matched to the code, in short:

- **Classes** by qualified name: enclosing namespaces plus class name.
- **Members** by name, signature and qualifiers.
- **Relationships** by source, target and kind.
- **Unmodeled code** is not checked.

Namespaces decide the qualified name, so they carry the match. Both ``namespace``
and ``package`` blocks in the diagram contribute to it, exactly as the
``namespace`` blocks do in C++: ``namespace unit_1 { class Foo }`` in the diagram
matches ``unit_1::Foo`` in the code. A ``package`` that is not a C++ namespace
changes the name and the class is reported as missing. Use ``package`` only for
real namespaces.

The exact rules per element, with parameters, overloads and types, are described
in :ref:`class-diagram-comparison`. Examples for ``namespace`` and ``package``
are in :ref:`class-diagram-namespaces`.

.. _unit-design-bazel:

Wiring in Bazel
---------------

``unit_design`` lists the PlantUML diagrams per view, and
``unit(unit_design = ...)`` refers to it. The ``unit`` adds the implementation,
the tests and the certified scope:

.. tab-set::
   :sync-group: unit-build

   .. tab-item:: unit
      :sync: unit

      .. literalinclude:: ../../examples/seooc/unit_1/BUILD.txt
         :language: starlark
         :start-at: unit(
         :end-at: )

   .. tab-item:: unit_design
      :sync: unit-design

      .. literalinclude:: ../../examples/seooc/unit_1/docs/BUILD.txt
         :language: starlark
         :start-at: unit_design(

.. list-table::
   :header-rows: 1
   :widths: 25 75

   * - Attribute
     - Meaning
   * - ``unit_design``
     - The ``unit_design`` targets with the design of this unit.
   * - ``implementation``
     - The targets that implement the design, for example ``cc_library``. The
       checks read the C++ code of these targets.
   * - ``tests``
     - The test targets that verify the implementation, see
       :doc:`../verification`.
   * - ``additional_scope_targets``, ``additional_scope_packages``
     - Further code the implementation depends on, see
       :doc:`certified_scope`.
   * - ``design_name``
     - The name of the unit in the static architecture design, if it differs
       from the target name, see :ref:`static-design-bazel`.

``unit_design`` takes the files of a view in ``static`` (class diagrams) and
``dynamic`` (sequence diagrams). Each view accepts several files, see
:doc:`structuring`, and ``.rst`` or ``.md`` pages next to the diagrams, see
:doc:`design_pages`.

The ``maturity`` of the ``unit`` decides how findings are treated: in
``release`` they fail the build or test, in ``development`` they are warnings,
see :doc:`../maturity_and_findings`.

Checks
------

The design is checked when the ``unit`` is tested. The checks are specified in
the :doc:`class design validator
<../../development/validator_specs/class_design_implementation>`.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Class presence
     - A class or free function of the design does not exist in the code, or is
       a different kind of entity.
   * - Member consistency
     - A modeled method, field, type alias or enum literal does not exist in
       the code or differs in type, visibility or qualifiers.
   * - Relationship consistency
     - A modeled inheritance, composition or dependency does not exist in the
       code.
   * - Template consistency
     - The template parameters of a modeled class or method do not match the
       code.

Sequence diagrams of the unit design are rendered only; the test does not
check them, see :doc:`sequence_diagrams`.

Rule reference
--------------

- :bzl:obj:`unit_design`
- :bzl:obj:`unit`
