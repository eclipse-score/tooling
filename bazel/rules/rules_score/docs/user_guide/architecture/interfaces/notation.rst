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

Interface Notation
==================

Public and internal API are written in the same PlantUML class-diagram
notation. This page lists what the parser reads from it. Everything else
(colors, notes, layout) is ignored.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Methods, qualifiers and parameter types end up in checks and in the
      generated failure-mode records. Only notation the parser knows is
      reflected there.

   .. grid-item-card:: :octicon:`tools;1em` How

      Declare an ``interface`` (or ``class``) with ``+`` methods, inside
      ``namespace`` blocks that mirror the static design.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Each method is available to sequence checks and, for the public API, to
      the safety analysis.

.. note::

   Write the ``class`` or ``interface`` keyword in every file. A file without
   it may be detected as a component diagram. The public API accepts class
   diagrams only.

Interfaces and methods
----------------------

The same interface as a diagram and as the C++ it describes:

.. tab-set::
   :sync-group: notation-methods

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../_assets/notation_methods.puml
         :align: center
         :alt: Interface with three methods

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../../_assets/notation_methods.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: C++
      :sync: cpp

      .. code-block:: cpp

          namespace safety_software_seooc_example {

          class SampleLibraryAPI {
           public:
              virtual ~SampleLibraryAPI() = default;
              virtual int GetNumber() = 0;
              virtual bool Set(const Key& key, Value& value) = 0;  // in key, out value
              virtual void Reset() = 0;
          };

          }  // namespace safety_software_seooc_example

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Notation
     - Meaning
   * - ``+ Name(params): type``
     - Public method with return type. Only public methods are part of the
       API.
   * - ``{abstract}``
     - Abstract method.
   * - ``in`` / ``out`` / ``inout`` before a parameter
     - Direction of the parameter.
   * - ``[0..1]`` after a parameter type
     - Multiplicity. Shown in the record, not checked.
   * - ``max<T>(a, b)``
     - Method template parameters.
   * - ``namespace x { ... }``
     - Nesting that forms the interface UID, see :ref:`interface-uids`.

Qualifiers and overloads
------------------------

``const`` qualification may be written as a bare qualifier after the
parameter list or as ``<<const>>`` before or after the return type. All three
spellings mean the same declaration and combine with ``noexcept``:

.. code-block:: text

    + Empty() const noexcept : bool
    + Empty() <<const>> noexcept : bool
    + Empty() : bool <<const>> noexcept

Const and non-const methods with the same name and parameter types are distinct
overloads, so both stay in the generated record:

.. tab-set::
   :sync-group: notation-const

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../_assets/notation_const.puml
         :align: center
         :alt: Class with const and non-const overloads

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../../_assets/notation_const.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: C++
      :sync: cpp

      .. code-block:: cpp

          class Engine {
           public:
              int& Value();
              const int& Value() const;
              bool Empty() const noexcept;
          };

A ``const`` after the return type without parentheses is not accepted. A
``const`` that follows ``*`` belongs to the type (``const int* const``); the
form ``int const`` is not supported, write ``const int``.

Operators, constructors and conversions
---------------------------------------

- Constructors and destructors are public methods like any other.
- ``operator()`` and conversion operators are written as methods; the record
  name uses a readable form, for example ``operator_call``. An operator without
  such a name fails the build.
- A callable handed over by a user is modeled as a callback, see
  :doc:`callbacks`.

Free functions
--------------

A function that belongs to no class is declared as an ``entity`` with the
``<<function>>`` stereotype inside a ``namespace``. The entity is only a
container: its methods become free functions of the enclosing namespace.

.. tab-set::
   :sync-group: notation-free

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../_assets/notation_free_functions.puml
         :align: center
         :alt: Free functions of a namespace

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../../_assets/notation_free_functions.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: C++
      :sync: cpp

      .. code-block:: cpp

          namespace amp::algorithm {

          auto clamp(auto value, auto min, auto max);
          template <typename T>
          T max(T a, T b);

          }  // namespace amp::algorithm

This declares ``amp.algorithm.clamp`` and ``amp.algorithm.max``. An ``entity``
without ``<<function>>`` is not modeled; use ``class``, ``interface`` or
``struct``.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every file has the ``class``
  or ``interface`` keyword.
- :octicon:`check-circle-fill;1em;sd-text-success` Methods are ``+`` public and
  carry their ``const`` and ``noexcept`` qualifiers.
- :octicon:`check-circle-fill;1em;sd-text-success` Namespaces mirror the static
  design for an internal interface.
- :octicon:`check-circle-fill;1em;sd-text-success` Free functions are in an
  ``entity <<function>>`` inside a namespace.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Conflicting declarations
     - Files of one view declare the same element with a different element
       type, stereotype or member.
   * - Record names
     - Two public methods collide in a record name (TRLC ignores case and
       ``_``), or an operator has no readable name.
   * - Class diagram detection
     - A file has no ``class`` or ``interface`` keyword and is read as another
       diagram type.

The complete syntax is in the parser's
`class diagram guide <https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/class-diagram.md>`_.

Rule reference
--------------

- :bzl:obj:`architectural_design`
