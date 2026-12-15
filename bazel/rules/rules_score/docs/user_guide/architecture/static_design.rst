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

Static Design
=============

The static view describes the **structural organisation** of your software:
which components and units exist, how they nest and which interfaces they bind.
It is the first diagram you write: the interfaces, the sequences and the Bazel
targets all refer to its elements.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      The static design is the modeled structure that requirements,
      interfaces and sequences refer to. It must match the Bazel targets that
      implement it, see :doc:`modeling`.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw a PlantUML component diagram with a stereotype per element, bind
      the interfaces, and list the file in ``architectural_design.static``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every ``component`` and ``unit`` target has a matching diagram element
      and vice versa; interface bindings are checked against the public and
      internal API.

What the build reads
--------------------

The build does not interpret a picture. It reads a small set of PlantUML
constructs from the diagram and ignores the rest (colors, notes, layout):

.. list-table::
   :header-rows: 1
   :widths: 30 70

   * - You write
     - The build understands
   * - ``package`` or ``component`` with a stereotype
     - An architecture element of the kind the stereotype names, see
       :ref:`static-stereotypes`.
   * - Nesting of elements
     - Containment: SEooC, component, unit. Mirrors the Bazel hierarchy and
       forms the element UID, see :ref:`element-uids`.
   * - ``interface`` and a binding line (``-``, ``-(``)
     - Which element provides and which requires an interface, see
       :ref:`static-interface-bindings`.

Anything outside this table is documentation for the reader only. Do not
express structure through colors, notes or layout.

Building the diagram
--------------------

Start with the SEooC and add one level at a time.

.. steps::

   .. step:: Draw the SEooC boundary

      One ``<<SEooC>>`` element per ``dependable_element``. Its name must be
      the name of that target.

      .. code-block:: text

          package safety_software_seooc_example <<SEooC>> {
          }

   .. step:: Add the components

      Nest a ``<<component>>`` for every ``component`` target. Components may
      nest into further components.

      .. code-block:: text

          package safety_software_seooc_example <<SEooC>> {
              component component_example <<component>> {
              }
          }

   .. step:: Add the units

      Nest a ``<<unit>>`` inside the component that owns it. A unit directly
      under the SEooC is an error.

      .. code-block:: text

          package safety_software_seooc_example <<SEooC>> {
              component component_example <<component>> {
                  component unit_1 <<unit>>
                  component unit_2 <<unit>>
              }
          }

   .. step:: Bind the interfaces

      Declare each interface and bind it to its provider and consumer, see
      :ref:`static-interface-bindings`. Do this before the sequences: a call
      between two elements is only valid if they share an interface.

      .. code-block:: text

          interface InternalInterface
          unit_1 -l-( InternalInterface
          unit_2 -r- InternalInterface

   .. step:: Implement the real architecture

      Create a Bazel target for every element, with the same name and parent,
      see :doc:`modeling`. The build compares both sides.

The finished example:

.. tab-set::
   :sync-group: diagram

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../_assets/interface_bindings.puml
         :align: center
         :alt: Static design of a SEooC with a component, its units and interfaces

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../_assets/interface_bindings.puml
         :language: text
         :start-at: @startuml

.. _static-stereotypes:

Stereotypes
-----------

The stereotype is what makes a PlantUML element an architecture element. The
build identifies elements by it, not by the PlantUML keyword, so you must write
one on every SEooC, component and unit. Both ``package`` and ``component`` are
accepted as the keyword at each level.

.. list-table::
   :header-rows: 1

   * - Stereotype
     - Valid PlantUML keywords
     - Meaning
     - Bazel rule
   * - ``<<SEooC>>``
     - ``package``, ``component``
     - Safety Element out of Context boundary
     - ``dependable_element``
   * - ``<<component>>``
     - ``component``, ``package``
     - Architectural component
     - ``component``
   * - ``<<unit>>``
     - ``component``, ``package``
     - Leaf implementation unit
     - ``unit``

A missing or wrong stereotype is reported, not guessed:

- An element without a stereotype is not an architecture element. Its Bazel
  target is reported as missing in the diagram.
- A stereotype that differs from the Bazel rule (``<<component>>`` for a
  ``unit`` target) is reported as a missing and an extra element.
- A plain ``package`` without a stereotype cannot be the left side of an
  interface binding.
- An element that binds an interface is a ``component``, or a ``package`` with
  ``<<SEooC>>`` or ``<<component>>``. A ``<<unit>>`` ``package`` cannot bind;
  declare a ``<<unit>>`` that binds interfaces with the ``component`` keyword.

.. _static-interface-bindings:

Interface bindings
------------------

A ``component`` with a stereotype (``<<SEooC>>``, ``<<component>>`` or
``<<unit>>``) and a ``package`` with ``<<SEooC>>`` or ``<<component>>`` can bind
directly to an interface using the lollipop syntax:
``-`` provides the interface, ``-(`` requires it. The element is on the left,
the interface on the right.

.. code-block:: text

    interface SampleLibraryAPI
    safety_software_seooc_example -d- SampleLibraryAPI   ' SEooC provides: public API

    interface InternalInterface                          ' declared inside component_example
    unit_1 -l-( InternalInterface                        ' unit_1 requires
    unit_2 -r- InternalInterface                         ' unit_2 provides

.. _static-public-vs-internal:

Public or internal API
~~~~~~~~~~~~~~~~~~~~~~

The place where you declare the interface decides its kind:

.. list-table::
   :header-rows: 1
   :widths: 20 40 40

   * - Kind
     - Declared in the static design
     - Bound by
   * - Public API
     - At the top level, outside the ``<<SEooC>>`` element.
     - The ``<<SEooC>>`` element, which provides it to the environment.
   * - Internal API
     - Inside the ``<<SEooC>>``, a ``<<component>>`` or a ``<<unit>>``.
     - The elements of the SEooC that provide and require it.

Each kind needs a class diagram that declares its methods, see
:doc:`interfaces`.

.. _static-named-ports:

Named ports
~~~~~~~~~~~

When an element needs an explicitly named, standalone binding point, for example
to distinguish multiple provided interfaces without attaching them to a specific
child unit, declare a ``portin`` / ``portout`` inside the ``<<SEooC>>`` or
``<<component>>`` element instead of binding directly on a child element.
``portin`` goes with ``-(`` (required), ``portout`` with ``-`` (provided):

.. tab-set::
   :sync-group: ports

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../_assets/named_ports.puml
         :align: center
         :alt: Named ports of a SEooC

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../_assets/named_ports.puml
         :language: text
         :start-at: @startuml

.. _element-uids:

Element UIDs
------------

Every element gets a unique identifier (UID) from the parser. You never write
it: the UID is the names of the enclosing ``package`` / ``component`` /
``namespace`` blocks and the element's own name, joined with ``.``. ``::`` and
``.`` are the same separator. An alias (``as X``) is only a local reference key
and not part of the UID.

.. list-table::
   :header-rows: 1
   :widths: 40 60

   * - Element in the static design
     - UID
   * - ``safety_software_seooc_example`` (``<<SEooC>>``)
     - ``safety_software_seooc_example``
   * - ``component_example`` inside the SEooC
     - ``safety_software_seooc_example.component_example``
   * - ``unit_1`` inside ``component_example``
     - ``safety_software_seooc_example.component_example.unit_1``

Elements with the same UID are the same architecture element. The UID is what
the consistency checks compare: the Bazel targets (:doc:`modeling`), the
class diagrams of the interfaces (:ref:`interface-uids`) and the participants
of sequence diagrams (:doc:`dynamic_design`). To change a UID, change the
nesting or the name. The full rules are in the parser's
`element identifiers guide <https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/element-identifiers.md>`_.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Every SEooC, component and
  unit has a stereotype.
- :octicon:`check-circle-fill;1em;sd-text-success` Names and nesting equal the
  Bazel targets, see :doc:`modeling`.
- :octicon:`check-circle-fill;1em;sd-text-success` A unit sits inside a
  component, never directly in the SEooC.
- :octicon:`check-circle-fill;1em;sd-text-success` Interfaces are bound with
  ``-`` or ``-(``, element on the left.
- :octicon:`check-circle-fill;1em;sd-text-success` The public interfaces are
  declared at the top level and bound by the SEooC, the internal interfaces
  inside it.
- :octicon:`check-circle-fill;1em;sd-text-success` A large diagram is split,
  see :doc:`splitting_diagrams`.

Checks
------

The comparison with the Bazel targets is listed in :doc:`modeling`. These checks
apply to the diagram itself and to its files as a group. Merging and anchoring
are specified in the
:doc:`component_model validator <../../development/validator_specs/component_model>`,
the binding rules in the PlantUML parser documentation
(``plantuml/parser/docs/component-diagram.md``).

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Interface binding
     - An interface is on the left of a binding, a binding has two interface
       ends, mixed provide and require markers are used, or a port role
       disagrees with the marker (``portin`` with ``-``).
   * - Plain package binding
     - A ``package`` without ``<<SEooC>>`` or ``<<component>>`` binds an
       interface.
   * - Interface declaration
     - An interface of the static design is not declared in the public or
       internal API, see :doc:`interfaces`.
   * - Cross-file declaration
     - Files of the ``static`` view declare the same element with a different
       stereotype or element type.
   * - Single home
     - The children of one parent are spread over several files and no file
       holds all of them, see :doc:`splitting_diagrams/multiple_files`.
   * - Case-only duplicates
     - Two elements of one kind differ only in letter case, see the
       :doc:`bazel_component validator <../../development/validator_specs/bazel_component>`.

Files of other repositories
---------------------------

A SEooC may span repositories: the ``static`` view lists diagrams of other
repositories like its own. They stage below ``static/_repos/<module>/`` at their
repository-relative path. A diagram may only ``!include`` fragments of its own
repository, see :doc:`dynamic_design`.

Rule reference
--------------

- :bzl:obj:`architectural_design`
- :bzl:obj:`unit`
- :bzl:obj:`component`
