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

Interfaces
==========

An interface is the contract through which elements use each other. It is
declared as a PlantUML *class diagram* and bound to its provider and consumer
in the :doc:`static design <static_design>`. ``rules_score`` distinguishes two
kinds, each with its own view and attribute: the **public API** between the
SEooC and its environment, and the **internal API** between the components and
units inside the SEooC.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Interfaces are where elements depend on each other and where failures
      propagate. The **public API is the basis of the software safety
      analysis**: every public method needs a failure mode. Declaring
      interfaces separately from the structure lets the build check that the
      structure, the behaviour and the safety analysis use the same
      operations.

   .. grid-item-card:: :octicon:`tools;1em` How

      Declare each interface as a class diagram, list it in ``public_api`` or
      ``internal_api`` and bind it in the static design. The subpages explain
      each step.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every interface drawn in the static design is declared, every call in a
      sequence diagram resolves to a declared method, and every public method
      is open for a failure mode.

.. _interface-kinds:

Public or internal API
----------------------

Where you declare the interface in the static design decides its kind:

- An interface **declared at the top level** and bound by the ``<<SEooC>>``
  element is **public API**: it is what the environment of the SEooC sees.
- An interface **declared inside** the SEooC, a component or a unit is
  **internal API**: only elements of the SEooC see it.

.. list-table::
   :header-rows: 1
   :widths: 22 39 39

   * -
     - :doc:`Public API <interfaces/public_api>`
     - :doc:`Internal API <interfaces/internal_api>`
   * - Between
     - The SEooC and its environment.
     - Components or units inside the SEooC.
   * - Bound in the static design
     - At the top level, from the ``<<SEooC>>`` element:
       ``SEooC -d- Interface``.
     - Inside a component or unit: ``unit_1 -l-( Interface``,
       ``unit_2 -r- Interface``.
   * - Safety analysis
     - Basis of the analysis: one ``ApiMethod`` record per method, linked from
       ``FailureMode.interface``.
     - No records.
   * - Checked against
     - Static design, sequence diagrams between an actor and the SEooC.
     - Static design, sequence diagrams between elements of the SEooC.
   * - Attribute
     - ``public_api`` (needs ``package``)
     - ``internal_api``

Keep the public API as small as the requirements allow. Promote an interface
from internal to public only when an external requirement forces it, see
:doc:`decomposition`.

The static design shows both bindings: ``SampleLibraryAPI`` hangs from the
``<<SEooC>>``, ``InternalInterface`` sits inside ``component_example``.

.. tab-set::
   :sync-group: bindings

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../_assets/interface_bindings.puml
         :align: center
         :alt: Public and internal interface bindings in the static design

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../_assets/interface_bindings.puml
         :language: text
         :start-at: @startuml

.. _interface-workflow:

Writing an interface
--------------------

.. steps::

   .. step:: Bind it in the static design

      Declare the interface and bind it with ``-`` (provides) or ``-(``
      (requires). The place decides public or internal, see above and
      :ref:`static-interface-bindings`.

   .. step:: Declare its methods

      Write a class diagram with the interface and its methods, in the
      notation of :doc:`interfaces/notation`. A callback gets the stereotype
      described in :doc:`interfaces/callbacks`.

   .. step:: Add the file to the view

      ``public_api`` for the public API, ``internal_api`` for the internal API.
      The public API also needs ``package``.

   .. step:: Use it in a sequence

      Calls between elements name these methods, see :doc:`dynamic_design`.

.. _interface-uids:

Interface UIDs
--------------

Interfaces get their UID like every architecture element: the enclosing
``namespace`` / ``package`` / ``component`` names and the interface name, joined
with ``.`` (see :ref:`element-uids`). You never write it. The static design and
the class diagrams are matched by it:

.. list-table::
   :header-rows: 1
   :widths: 14 40 46

   * - API
     - UID
     - Matched with the static design by
   * - Public
     - ``safety_software_seooc_example.SampleLibraryAPI``
     - The last segment, ``SampleLibraryAPI``, case-sensitive. The interface is
       a top-level element of the static design.
   * - Internal
     - ``safety_software_seooc_example.component_example.InternalInterface``
     - The whole UID. The class diagram nests the interface in the same
       namespaces as the static design nests it in components.

Methods have no UID of their own. A public method becomes a TRLC record, whose
name is derived from the interface UID, see :ref:`api-method-records`.

.. toctree::
   :hidden:
   :maxdepth: 1

   interfaces/notation
   interfaces/public_api
   interfaces/internal_api
   interfaces/callbacks

Checks
------

Both kinds are checked against the static design and the sequence diagrams.
The checks are listed on the subpages:

- :ref:`Public API checks <public-api-checks>`
- :ref:`Internal API checks <internal-api-checks>`
- :ref:`Callback checks <callback-checks>`

Rule reference
--------------

- :bzl:obj:`architectural_design`
