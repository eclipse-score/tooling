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

Designing the Internals of a Unit
=================================

The build checks that the unit design matches the code; it cannot tell whether
the internals are *good*. Deciding which classes belong in a unit and what the
design has to show is a design activity, covered here. Whether something should
be a unit at all is decided earlier, see :doc:`../architecture/decomposition`.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A unit with several responsibilities, a wide interface or unclear
      ownership is hard to test and a frequent source of failure modes.

   .. grid-item-card:: :octicon:`tools;1em` How

      Give the unit one purpose, derive its classes from it, narrow the
      interface and model only what a reviewer needs.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A small, cohesive class structure whose every public method has a
      requirement to trace and a test to run.

Designing the unit
------------------

.. steps::

   .. step:: State the purpose

      Describe the unit in one sentence without "and". If you cannot, the unit
      is probably two units, see :doc:`../architecture/decomposition`.

   .. step:: Identify the classes

      Derive the classes from the purpose. The class diagram should read as a
      small set of classes that share data and collaborate for that single
      purpose. If two clusters of classes never reference each other, split the
      unit.

   .. step:: Narrow the interface

      Expose only the methods that the unit's requirements and its
      :doc:`internal or public API <../architecture/interfaces>` demand. Every
      public method becomes a test obligation and, for the public API, a
      safety-analysis entry point.

   .. step:: Decide ownership and lifetime

      Model how objects are constructed and owned, for example with a
      ``unique_ptr`` composition. Unclear ownership is a frequent source of
      failure modes.

   .. step:: Choose what to model

      Add what a reviewer needs to reason about correctness and testability,
      see below. Leave the rest out.

For example, ``Bar`` of ``unit_2`` owns the ``Foo`` of ``unit_1``. The member
makes the ownership visible in the design:

.. tab-set::
   :sync-group: unit-ownership

   .. tab-item:: Diagram
      :sync: diagram

      .. uml:: ../../examples/seooc/unit_2/docs/unit_2_class_diagram.puml
         :align: center
         :alt: Bar owns a unique_ptr to unit_1::Foo

   .. tab-item:: PlantUML
      :sync: puml

      .. literalinclude:: ../../examples/seooc/unit_2/docs/unit_2_class_diagram.puml
         :start-at: class Bar
         :end-at: }

Deciding what to model
----------------------

The design is the contract: it is validated against the code, so every modeled
element must exist there. Model what must be reviewed and traced, not an
exhaustive dump of the code.

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - Model
     - Leave out
   * - Classes that carry the unit's responsibility.
     - Incidental helper classes and types.
   * - Public methods of the interface, with parameters and qualifiers.
     - Private helpers that no requirement or test refers to.
   * - Data members that hold state or ownership.
     - Members that only exist for implementation convenience.
   * - Relationships: inheritance, composition, dependency.
     - Includes and forward declarations.
   * - Calls that show a non-trivial collaboration (sequence).
     - Every getter, setter and trivial forwarding call.

Implementation-only members are allowed, so the design may stay smaller than
the code. The reverse fails the test: a design-only member that does not exist in
the code is reported, see :doc:`class_diagrams`.

Anti-patterns
-------------

- **God class** — one class that accumulates unrelated responsibilities because
  it was the first one created. Split as soon as a second responsibility
  appears.
- **Wide interface** — public methods added for convenience. Each one is a
  contract with the caller and costs a test, a requirement and possibly a
  failure mode.
- **Hidden ownership** — raw pointers or shared state without a modeled owner.
  Show who creates and who destroys.
- **Code mirror** — a diagram that repeats every private helper. It hides the
  concept and breaks on every refactoring.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` The purpose of the unit fits
  one sentence without "and".
- :octicon:`check-circle-fill;1em;sd-text-success` Every public method is
  demanded by a requirement or an interface.
- :octicon:`check-circle-fill;1em;sd-text-success` Ownership and lifetime of
  every object are visible in the design.
- :octicon:`check-circle-fill;1em;sd-text-success` The diagram shows only what a
  reviewer needs.

Checks
------

None: the build cannot judge the quality of a design. It checks the class
diagrams against the code, see :doc:`class_diagrams`.

Rule reference
--------------

- :bzl:obj:`unit_design`
- :bzl:obj:`unit`
