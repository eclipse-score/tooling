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

.. _unit-certified-scope:

Certified Scope
===============

The certified scope is the set of code that a ``dependable_element`` **covers
with its safety documentation**: the requirements, design, tests and safety
analysis that the element delivers claim to cover exactly this code. The
dependable-element verdict
compares it with the code that the implementation of every unit actually
reaches through ``deps``, directly and transitively, and reports everything
that nobody declared.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A unit implementation pulls in more code than it names: a header-only
      library, a helper in another package, a third-party library. Undeclared
      code ships with the element but has no design, no test and no analysis.

   .. grid-item-card:: :octicon:`tools;1em` How

      Every unit certifies its ``implementation`` targets implicitly. List
      other dependencies it certifies in ``additional_scope_targets`` or
      ``additional_scope_packages``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A dependency outside every certified scope, whether the implementation
      names it directly or pulls it in transitively, fails the element test,
      or only warns in ``development`` maturity. No code enters the element
      unnoticed.

What is certified
-----------------

Two sources contribute to the certified scope of a unit:

- **Implicitly**, the targets in ``unit.implementation``.
- **Explicitly**, the targets in ``additional_scope_targets`` and the packages
  in ``additional_scope_packages``.

In the minimal example ``my_unit_lib`` depends on the header-only
``my_unit_hdr``, so the unit certifies it explicitly:

.. literalinclude:: ../../examples/minimal/BUILD
   :language: starlark
   :start-at: unit(
   :end-at: )
   :emphasize-lines: 3

Scopes add up: a ``component`` certifies the scopes of its units and nested
components, and a ``dependable_element`` certifies the scopes of all its
components plus those of the elements in its ``deps``. A dependency is therefore
covered when **any** unit of the element, or a dependency element, certifies it;
the unit that uses it does not have to be the one that declares it. Code of
another unit is covered by that unit's ``implementation``.

Writing a scope entry
---------------------

``additional_scope_targets`` takes Bazel labels relative to the unit's
package. ``additional_scope_packages`` takes package selectors:

.. list-table::
   :header-rows: 1
   :widths: 40 60

   * - Entry
     - Covers
   * - ``:my_unit_hdr`` or ``//pkg:my_unit_hdr``
     - This one target.
   * - ``//third_party/foo``
     - All targets of the package ``//third_party/foo``.
   * - ``//third_party/foo/...``
     - All targets of the package and of every package below it.
   * - ``@repo//pkg:lib`` or ``@repo//pkg/...``
     - The same, in an external repository.

Entries and dependencies must belong to the same repository to match. Choose the
narrowest entry that fits: every target in scope is code you vouch for.

How the check works
-------------------

Transitive dependencies count. If the implementation depends on ``//pkg:a`` and
``//pkg:a`` depends on ``//third_party:b``, then ``//third_party:b`` must be
covered as well, even though no unit names it. List it in
``additional_scope_targets``, or use a package selector such as
``//third_party/...`` in ``additional_scope_packages``.

.. uml:: ../../_assets/scope_check.puml
   :align: center
   :alt: Scope check

.. steps::

   .. step:: Collect the dependencies

      For every ``unit`` an aspect walks ``deps``, ``implementation_deps`` and
      ``exported_deps`` of its ``implementation`` targets and collects each
      label it reaches, transitively. Test targets are not walked: test-only
      libraries such as GoogleTest need no scope.

   .. step:: Collect the certified scopes

      The ``dependable_element`` unites the scopes of all its components and of
      the elements in its ``deps``.

   .. step:: Compare

      Every collected label must match an exact target, its package, or a
      package subtree containing it.

The check runs in the ``dependable_element`` verdict test, not when a single
unit is tested.

Fixing a violation
------------------

An uncovered dependency is reported with the unit, the dependency and the
reason:

.. code-block:: text

   Unit //pkg:MyUnit depends on //other/unrelated:thing, but the dependency
   is not in any certified scope (package '//other/unrelated' is not covered).

.. steps::

   .. step:: Decide whether the code belongs to the unit

      Is the dependency part of what this unit certifies? If it is code of your
      own with its own responsibility, make it a ``unit`` with design and tests
      instead, see :doc:`../architecture/decomposition`.

   .. step:: Declare it or remove it

      If the code belongs to the unit, add the narrowest matching entry to
      ``additional_scope_targets`` or ``additional_scope_packages``.
      If not, remove the dependency from the implementation.

   .. step:: Test again

      The message disappears once the dependency is covered.

Maturity
--------

The ``maturity`` of the ``dependable_element`` decides the severity. In
``release`` (default) an uncovered dependency fails ``bazel test``. In
``development`` it is a warning, so you can work on the design before the scope
is complete, see :doc:`../maturity_and_findings`.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every dependency of the
  implementation is covered by a certified target, package or package subtree.
- :octicon:`check-circle-fill;1em;sd-text-success` Entries are as narrow as
  possible: a target before a package before a package tree.
- :octicon:`check-circle-fill;1em;sd-text-success` Code with its own
  responsibility is a ``unit``, not an additional scope entry.
- :octicon:`check-circle-fill;1em;sd-text-success` The element tests without
  scope warnings before release.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Dependency in scope
     - A target reached directly or transitively through ``deps``,
       ``implementation_deps`` or ``exported_deps`` of an implementation target
       is neither an implementation target, nor covered by a scope entry of the
       element or its dependency elements. A warning in ``development``
       maturity.

The matching rules, the transitive collection and the messages are specified in
the :doc:`scope check <../../reference/tools/scope_check>`.

Rule reference
--------------

- :bzl:obj:`unit`
- :bzl:obj:`component`
- :bzl:obj:`dependable_element`
