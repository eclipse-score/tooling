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

.. _class-diagrams:

Class Diagrams
==============

The class diagram is the **static view** of the unit design. It models the
contract of the unit, not every implementation detail: each modeled class and
member must match the C++ implementation, extra implementation members are
allowed. The patterns below use the same fixtures as the validator integration
tests.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      The class diagram is the unit's contract. It is only useful if the code
      keeps it.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw the classes, members and relationships with the patterns below,
      list the file in ``unit_design.static`` and match names, parameter
      types, visibility and qualifiers.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A design-only member that does not exist in the C++ code fails the unit
      verdict of ``bazel test``.

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - You want to model
     - See
   * - Methods, overloads and qualifiers
     - `Methods and overloads`_
   * - Class and method templates
     - `Templates`_
   * - Method modifiers
     - `Method modifiers`_
   * - Fields, type aliases and enums
     - `Members, aliases and enums`_
   * - Types, const and operators
     - `Types and operators`_
   * - Inheritance, composition and dependencies
     - `Relationships`_
   * - Namespace-level functions
     - `Free functions`_
   * - A class in several diagrams
     - `Declaring a class in several diagrams`_
   * - How design and code are compared
     - `How the comparison works`_
   * - Namespaces and packages
     - `Namespaces and packages`_

.. _class-diagram-comparison:

How the comparison works
------------------------

The C++ sources of the ``unit`` ``implementation`` targets are parsed with
libclang into a class model, which is compared with the class diagrams. The
comparison runs **from the design to the code**: every modeled element must be
found and agree with its counterpart. Code elements without a counterpart in the
design are ignored.

.. list-table::
   :header-rows: 1
   :widths: 22 40 38

   * - Element
     - Compared
     - Tolerated
   * - Class, struct, enum, interface
     - Qualified name and kind. An ``interface`` is a C++ class with only pure
       virtual methods, otherwise it is a ``class`` or ``abstract class``.
     - Classes that are not modeled.
   * - Method
     - Name, visibility, return type, parameters and modifiers (``const``,
       ``static``, ``virtual``, ``abstract``, ``override``, ``noexcept``,
       constructor, destructor).
     - Methods that are not modeled.
   * - Parameters
     - Position, name, type and ``...`` pack marker. A listed prefix is enough:
       the design may leave out trailing code parameters. An empty list means
       the code method has no parameters.
     - Default values, which are never read. Top-level ``const`` of a by-value
       parameter.
   * - Overloads
     - Each modeled overload is assigned to a different code overload.
     - Code overloads that are not modeled.
   * - Field
     - Name, type, visibility and ``static`` flag.
     - Fields that are not modeled.
   * - Type alias, enum literal
     - Alias name and original type, literal name and value.
     - Aliases and literals that are not modeled.
   * - Template parameters
     - Position, kind and pack marker; names if the design gives them. The
       design may leave out trailing parameters.
     - Defaults and constraints, which are not modeled.
   * - Relationship
     - Source, target and kind.
     - Relationships that are not modeled.

Names and types:

- A class is identified by its qualified name. ``namespace`` and ``package``
  blocks of the diagram and the enclosing namespaces and classes of the C++
  declaration both form it, with ``::`` and ``.`` as equivalent separators. See
  :ref:`class-diagram-namespaces`.
- Types are compared as written, after only whitespace around ``*`` and ``&``
  and a leading ``std::`` on fixed-width integers are normalized. An unqualified
  code type does not match a qualified design type, so spell types as in the
  code. ``const`` in the type, such as ``const int*``, is part of it.
- Template arguments are compared completely: ``Map<K, V>`` does not match
  ``Map<K, V, Compare>``.
- Specializations of one template share a single contract per qualified base
  name. Every specialization must satisfy it.

Relationship kinds are derived from the code, so the arrow you draw must be the
one the C++ declaration produces:

.. list-table::
   :header-rows: 1
   :widths: 40 30 30

   * - C++ declaration
     - Relationship
     - PlantUML
   * - Base class
     - Inheritance
     - ``<|--``
   * - Base class that is an interface
     - Implementation
     - ``<|..``
   * - Data member by value or ``unique_ptr<T>``
     - Composition
     - ``*--``
   * - Data member as pointer, reference, ``shared_ptr<T>`` or ``weak_ptr<T>``
     - Aggregation
     - ``o--``
   * - Parameter or return type by value
     - Association
     - ``-->``
   * - Parameter or return type as pointer or reference
     - Dependency
     - ``..>``

Only types of the unit's own code take part: standard library and external types
yield no relationship.

A mismatch is reported with the design element, the code element and both source
locations, so the finding names what to change.

.. _class-diagram-namespaces:

Namespaces and packages
-----------------------

A class is matched by its qualified name, for example ``vehicle.Engine``. The
enclosing ``namespace`` and ``package`` blocks of the diagram form the prefix,
and it must equal the C++ namespaces of the declaration. Both keywords have the
**same effect on the check**:

.. list-table::
   :header-rows: 1
   :widths: 24 38 38

   * -
     - ``namespace``
     - ``package``
   * - Contributes to the qualified name
     - Yes
     - Yes
   * - Must match a C++ namespace
     - Yes
     - Yes
   * - Intended meaning
     - Mirrors a C++ ``namespace``.
     - PlantUML's generic grouping box; here it still names a C++ namespace.

Use ``namespace`` when the diagram mirrors C++ namespaces, since the keyword says
what is meant. Use ``package`` for the same effect when you prefer the grouping
look. The two keywords can be nested in each other; every enclosing block adds
one segment to the prefix.

Take this C++ declaration:

.. literalinclude:: ../../patterns/class_design_implementation/positive_namespace_package_forms/implementation.cpp
   :language: cpp
   :lines: 14-

These diagrams all describe ``vehicle::Engine`` and ``vehicle::sensors::Probe``
and pass:

.. tab-set::
   :sync-group: namespace-form

   .. tab-item:: namespace
      :sync: namespace

      .. literalinclude:: ../../patterns/class_design_implementation/positive_namespace_package_forms/class_diagram_namespace.puml
         :language: text
         :lines: 14-

   .. tab-item:: package
      :sync: package

      .. literalinclude:: ../../patterns/class_design_implementation/positive_namespace_package_forms/class_diagram_package.puml
         :language: text
         :lines: 14-

   .. tab-item:: Qualified name
      :sync: qualified

      A qualified name adds to the enclosing scope. ``::`` and ``.`` are
      equivalent separators.

      .. literalinclude:: ../../patterns/class_design_implementation/positive_namespace_package_forms/class_diagram_qualified.puml
         :language: text
         :lines: 14-

   .. tab-item:: Root name
      :sync: root

      A leading ``::`` or ``.`` ignores the enclosing scope, so the block can
      be omitted.

      .. literalinclude:: ../../patterns/class_design_implementation/positive_namespace_package_forms/class_diagram_root.puml
         :language: text
         :lines: 14-

   .. tab-item:: Mixed
      :sync: mixed

      ``namespace`` and ``package`` may enclose each other, in either order.

      .. literalinclude:: ../../patterns/class_design_implementation/positive_namespace_package_forms/class_diagram_mixed.puml
         :language: text
         :lines: 14-

A group name that is not a C++ namespace fails. Here ``Vehicles`` yields
``Vehicles.Engine``, which the code does not declare, so the class is reported
as missing:

.. literalinclude:: ../../patterns/class_design_implementation/negative_group_not_cpp_namespace/class_diagram.puml
   :language: text
   :lines: 14-

The validator reports:

.. literalinclude:: ../../patterns/class_design_implementation/negative_group_not_cpp_namespace/expected.yaml
   :language: text
   :start-at: [Class]
   :dedent: 2

The same holds for a class that leaves out its namespace: a bare ``class Engine``
is ``Engine``, not ``vehicle.Engine``. Groups are therefore never purely
visual; each one must be a C++ namespace.

Methods and overloads
---------------------

List overloads separately. Match their parameter types, visibility and
qualifiers such as ``const`` and ``noexcept``. A nonempty parameter list may
omit trailing implementation parameters; an empty list must match zero.

.. tab-set::
   :sync-group: model

   .. tab-item:: C++
      :sync: cpp

      .. literalinclude:: ../../patterns/class_design_implementation/positive_method_features/transport.cpp
         :language: cpp
         :lines: 14-

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../patterns/class_design_implementation/positive_method_features/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/class_design_implementation/positive_method_features/class_diagram.puml

Method modifiers
----------------

Write the visibility first (``+``, ``-``, ``#``, ``~``), then the modifiers. The
forms in one row are equivalent:

.. list-table::
   :header-rows: 1
   :widths: 20 80

   * - Modifier
     - Forms
   * - ``static``
     - ``{static}`` or ``<<static>>`` before the name.
   * - ``virtual``
     - ``{virtual}`` or ``<<virtual>>`` before the name.
   * - ``abstract``
     - ``{abstract}`` or ``<<abstract>>``. Implies ``virtual``.
   * - ``override``
     - ``{override}``, ``<<override>>`` or a trailing ``override`` after the
       parameter list. Implies ``virtual``.
   * - ``const``
     - A trailing ``const``, or ``<<const>>`` before or after the return type.
       A ``const`` in a parameter or return type does not make the method
       ``const``.
   * - ``noexcept``
     - A trailing ``noexcept`` only.

``Check()`` and ``Check() const`` are different overloads; list both when the
code has both. A ``const`` difference fails in both directions. A trailing
``final`` is accepted; it is not one of the checked modifiers. C-style variadic
parameters (``...`` after the last parameter) are not validated.

.. tab-set::
   :sync-group: model

   .. tab-item:: Inheritance
      :sync: cpp

      .. literalinclude:: ../../patterns/class_design_implementation/positive_method_inheritance_features/transport.cpp
         :language: cpp
         :lines: 14-

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../patterns/class_design_implementation/positive_method_inheritance_features/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: ``final``
      :sync: final

      .. literalinclude:: ../../patterns/class_design_implementation/positive_method_final_features/class_diagram.puml
         :language: text
         :lines: 14-

Templates
---------

Include template parameters in the class or method declaration. A design may
omit trailing template parameters, but not skip positions or change their kind.

.. tab-set::
   :sync-group: model

   .. tab-item:: C++
      :sync: cpp

      .. literalinclude:: ../../patterns/class_design_implementation/positive_class_template_forms/implementation.cpp
         :language: cpp
         :start-at: template <typename T, typename U>
         :end-at: };

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../patterns/class_design_implementation/positive_class_template_forms/class_diagram.puml
         :language: text
         :start-at: class ordinary_template<T, U>
         :end-at: }
         :dedent: 4

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/class_design_implementation/positive_class_template_forms/class_diagram.puml

Template notation:

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Rule
     - Detail
   * - Parameter kinds
     - Type (``typename T``), non-type (``int N``) and template-template
       (``template<typename> class C``) parameters.
   * - ``class`` and ``typename``
     - Interchangeable for type parameters and the tail of a template-template
       parameter.
   * - Packs
     - The pack marker precedes the name: ``typename... Ts``, ``int... Ns``.
       ``typename Ts...`` is not supported. A legacy ``T`` or ``Ts...`` denotes
       a type parameter.
   * - Names
     - Optional. An omitted name is unconstrained; an explicit name must match.
       Unnamed non-type parameters need a built-in or unambiguous compound type
       such as ``int`` or ``std::size_t``.
   * - Quoted name
     - Write ``class Box<T>``, or quote it with an alias: ``class "Box<T>" as
       Box``. The template arguments of a specialization are dropped from the
       id.
   * - Absent or present
     - A class that is a template in the code needs its template list in the
       design. A design without one does not act as a wildcard.
   * - Defaults and constraints
     - Not modeled and not checked.

.. dropdown:: Template list missing in the design

   ``class Box`` does not match a C++ ``template <typename T> class Box``.

   .. tab-set::
      :sync-group: model

      .. tab-item:: C++
         :sync: cpp

         .. literalinclude:: ../../patterns/class_design_implementation/negative_template_missing_in_design/implementation.cpp
            :language: cpp
            :lines: 14-

      .. tab-item:: PlantUML
         :sync: puml

         .. literalinclude:: ../../patterns/class_design_implementation/negative_template_missing_in_design/class_diagram.puml
            :language: text
            :lines: 14-

      .. tab-item:: Finding
         :sync: finding

         .. literalinclude:: ../../patterns/class_design_implementation/negative_template_missing_in_design/expected.yaml
            :language: text
            :start-at: [Implementation]
            :dedent: 2

.. dropdown:: Method templates and parameter packs

   .. literalinclude:: ../../patterns/class_design_implementation/positive_method_template_pack_features/class_diagram.puml
      :language: text
      :lines: 14-

Specializations share one contract per qualified base name. Every matching
partial or full specialization must satisfy it; the arguments in the diagram
do not select a single specialization.

.. dropdown:: See a specialization

   .. tab-set::
      :sync-group: model

      .. tab-item:: C++ excerpt
         :sync: cpp

         .. literalinclude:: ../../patterns/class_design_implementation/positive_move_only_function_defined_primary/implementation.cpp
            :language: cpp
            :start-at: template <typename ReturnType, typename... ArgTypes
            :end-at: bool empty() const noexcept;

      .. tab-item:: PlantUML
         :sync: puml

         .. literalinclude:: ../../patterns/class_design_implementation/positive_move_only_function_defined_primary/class_diagram.puml
            :language: text
            :lines: 14-

      .. tab-item:: Diagram
         :sync: diagram

         .. uml:: ../../patterns/class_design_implementation/positive_move_only_function_defined_primary/class_diagram.puml

Members, aliases and enums
--------------------------

Match each modeled field's type, visibility and ``static`` flag. Type aliases
must match their original type; enum literals must match their values. Extra
implementation members are fine.

.. tab-set::
   :sync-group: model

   .. tab-item:: C++
      :sync: cpp

      .. literalinclude:: ../../patterns/class_design_implementation/positive_variable_features/transport.cpp
         :language: cpp
         :lines: 14-

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../patterns/class_design_implementation/positive_variable_features/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/class_design_implementation/positive_variable_features/class_diagram.puml

.. dropdown:: Enum example

   .. tab-set::
      :sync-group: model

      .. tab-item:: C++
         :sync: cpp

         .. literalinclude:: ../../patterns/class_design_implementation/positive_class_features/transport.cpp
            :language: cpp
            :start-at: enum class Mode
            :end-at: };

      .. tab-item:: PlantUML
         :sync: puml

         .. literalinclude:: ../../patterns/class_design_implementation/positive_class_features/class_diagram.puml
            :language: text
            :start-at: enum Mode {
            :end-at: }
            :dedent: 4

   For an alias, write ``using Speed = std::uint8_t`` inside the class.

Types are compared after limited normalization: ``std::uint8_t`` matches
``uint8_t`` and spacing around pointers is ignored. Low-level ``const`` still
matters; ``const int*`` does not match ``int*``.

Types and operators
-------------------

Types are compared as written, after the normalization described in
`How the comparison works`_. These cases are accepted:

.. list-table::
   :header-rows: 1
   :widths: 32 68

   * - Case
     - Pattern
   * - Top-level ``const`` on a by-value parameter is ignored. ``const int*``
       and ``const int&`` are not, they must match.
     - .. literalinclude:: ../../patterns/class_design_implementation/positive_top_level_const_features/class_diagram.puml
          :language: text
          :start-at: struct Allocator
          :end-at: }
   * - ``const`` after the type (east const) is the same as before it.
     - .. literalinclude:: ../../patterns/class_design_implementation/positive_east_const_types/class_diagram.puml
          :language: text
          :start-at: class Manager
          :end-at: }
   * - Multiplicities on return types.
     - .. literalinclude:: ../../patterns/class_design_implementation/positive_return_multiplicities/class_diagram.puml
          :language: text
          :start-at: class Example
          :end-at: }
   * - Qualified and root-qualified type names. A root-qualified design name
       must match the complete code name.
     - .. literalinclude:: ../../patterns/class_design_implementation/positive_scoped_type_names/class_diagram.puml
          :language: text
          :lines: 14-

Top-level ``const`` is only ignored on parameters. Return types, fields and alias
targets are compared as written. ``volatile`` is preserved but gets no special
handling.

Operators are methods named ``operator<symbol>``. Keyword operators and
conversion operators use the same notation:

.. tab-set::
   :sync-group: model

   .. tab-item:: Keyword operators
      :sync: keyword

      .. literalinclude:: ../../patterns/class_design_implementation/positive_keyword_operators/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Conversion operators
      :sync: conversion

      .. literalinclude:: ../../patterns/class_design_implementation/positive_conversion_operators/class_diagram.puml
         :language: text
         :lines: 14-

Relationships
-------------

Model relationships present in the implementation, such as inheritance,
composition and dependencies. Their source, target and kind must match.

.. tab-set::
   :sync-group: model

   .. tab-item:: C++
      :sync: cpp

      .. literalinclude:: ../../patterns/class_design_implementation/positive_relationship_features/transport.cpp
         :language: cpp
         :lines: 14-

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../patterns/class_design_implementation/positive_relationship_features/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/class_design_implementation/positive_relationship_features/class_diagram.puml

Free functions
--------------

Put namespace-level functions in an ``entity`` with stereotype
``<<function>>``. Names, parameters and return types match the C++ declarations;
list overloads separately.

.. tab-set::
   :sync-group: model

   .. tab-item:: C++
      :sync: cpp

      .. literalinclude:: ../../patterns/class_design_implementation/positive_free_function_features/functions.cpp
         :language: cpp
         :lines: 14-

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../patterns/class_design_implementation/positive_free_function_features/class_diagram.puml
         :language: text
         :lines: 14-

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../patterns/class_design_implementation/positive_free_function_features/class_diagram.puml

Declaring a class in several diagrams
-------------------------------------

A class may appear in several diagram files of one ``unit_design``, for example
an overview and a detail diagram. The class id alone identifies it, so the
declarations merge, whatever the spelling or alias. Specializations of one
template merge as well. A failure names the file and line of every conflicting
declaration.

.. tab-set::
   :sync-group: model

   .. tab-item:: Overview
      :sync: overview

      .. literalinclude:: ../../patterns/class_design_implementation/positive_overview_and_detail_merge/class_diagram_overview.puml
         :language: text
         :lines: 14-

   .. tab-item:: Detail
      :sync: detail

      .. literalinclude:: ../../patterns/class_design_implementation/positive_overview_and_detail_merge/class_diagram_detail.puml
         :language: text
         :lines: 14-

   .. tab-item:: Specializations
      :sync: specializations

      .. literalinclude:: ../../patterns/class_design_implementation/positive_partial_specializations_share_design_id/class_diagram_part1.puml
         :language: text
         :lines: 14-

      .. literalinclude:: ../../patterns/class_design_implementation/positive_partial_specializations_share_design_id/class_diagram_part2.puml
         :language: text
         :lines: 14-

These merges fail:

.. dropdown:: Conflicting redeclaration

   Another diagram redeclares a method with a different definition, or a
   different entity type, stereotype, template list or enum literal list.

   .. literalinclude:: ../../patterns/class_design_implementation/negative_conflicting_class_redeclaration/expected.yaml
      :language: text
      :start-at: [Class]
      :dedent: 2

.. dropdown:: Ids that differ only in case

   ``Engine`` and ``engine`` are reported as one duplicate class.

   .. literalinclude:: ../../patterns/class_design_implementation/negative_duplicate_class_id_case/class_diagram.puml
      :language: text
      :lines: 14-

   .. literalinclude:: ../../patterns/class_design_implementation/negative_duplicate_class_id_case/expected.yaml
      :language: text
      :start-at: [Class]
      :dedent: 2

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every class lives in the
  namespace of its C++ declaration.
- :octicon:`check-circle-fill;1em;sd-text-success` Methods match name, parameter
  types, visibility and qualifiers such as ``const`` and ``noexcept``.
- :octicon:`check-circle-fill;1em;sd-text-success` Fields and aliases match type,
  visibility and ``static`` flag; enum literals match their values.
- :octicon:`check-circle-fill;1em;sd-text-success` Every relationship exists in
  the code.
- :octicon:`check-circle-fill;1em;sd-text-success` Free functions are grouped in
  an ``entity`` with ``<<function>>``.

Checks
------

The checks run when the ``unit`` is tested. They compare the design with the
class model that the C++ parser extracts from the ``implementation`` targets.

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Entity presence
     - A modeled class or free function does not exist in the code, or is a
       different kind of entity.
   * - Method consistency
     - A modeled method does not match any overload of the code in name,
       parameter types, visibility or qualifiers.
   * - Member consistency
     - A modeled field, type alias or enum literal does not exist in the code or
       differs in type, visibility or value.
   * - Relationship consistency
     - A modeled relationship has a different source, target or kind than in the
       code.
   * - Template consistency
     - Template parameters differ in position, kind or name, or skip a
       position.
   * - Declaration merge
     - Several diagram files declare the same class differently, see
       :doc:`structuring`.
   * - Duplicate class
     - Two declarations have ids that differ only in case.

See the :doc:`class validator specification </development/validator_specs/class_design_implementation>`
for the matching rules and the :doc:`findings index </reference/findings>` for
failure cases.

Troubleshooting
---------------

.. dropdown:: What if a modeled method is missing?

   This fixture declares ``restart()`` in the design but not in the C++ class.
   The unit verdict reports the missing method.

   .. tab-set::
      :sync-group: model

      .. tab-item:: C++
         :sync: cpp

         .. literalinclude:: ../../patterns/class_design_implementation/negative_method_missing/transport.cpp
            :language: cpp
            :lines: 14-

      .. tab-item:: PlantUML
         :sync: puml

         .. literalinclude:: ../../patterns/class_design_implementation/negative_method_missing/class_diagram.puml
            :language: text
            :lines: 14-

Rule reference
--------------

- :bzl:obj:`unit_design`
- :bzl:obj:`unit`
