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

Multiple Files per View
=======================

Every view (``static``, ``public_api``, ``internal_api``, ``dynamic``) accepts
more than one ``.puml`` file. The files of one view are resolved together, as if
they were one diagram.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      One diagram per component keeps each picture readable while the model stays
      whole.

   .. grid-item-card:: :octicon:`tools;1em` How

      Draw an overview that bare-declares elements and detail files that give
      them a body. Pass all files to the same view attribute.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Matching declarations merge. Conflicts and ambiguities fail the build.

.. _overview-and-detail-diagrams:

Overview and detail diagrams
----------------------------

For a large architecture, pass more than one file to ``static``: one shared
**overview** diagram that bare-declares the SEooC boundary and its top-level
components, plus one or more **detail** diagrams that elaborate a component's
internals. A top-level element with a body in a detail file that matches a
nested declaration in the overview file (same name, element type and stereotype)
is implicitly anchored onto it, so the detail file needs no wrapper and no
repeated interfaces or relations:

.. tab-set::
   :sync-group: split-diagram

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../examples/seooc/design/overview_design.puml
         :align: center
         :alt: SEooC example overview design

      .. uml:: ../../../examples/seooc/design/static_design.puml
         :align: center
         :alt: SEooC example static design detail

   .. tab-item:: overview_design.puml
      :sync: overview

      .. literalinclude:: ../../../examples/seooc/design/overview_design.puml
         :language: text
         :start-at: @startuml

   .. tab-item:: static_design.puml
      :sync: source

      .. literalinclude:: ../../../examples/seooc/design/static_design.puml
         :language: text
         :start-at: @startuml

.. code-block:: starlark

    architectural_design(
        name   = "my_arch",
        static = ["overview_design.puml", "static_design.puml"],
    )

See ``examples/seooc/design`` for the full working pair.

Limitations
~~~~~~~~~~~

- Exactly one file must be the "home" for a given parent's full set of
  children: one diagram declares *all* of a parent's children; the others may
  declare the parent without children or with a subset of them. Interfaces are
  exempt.
- Anchoring only fires for a top-level element with a body that matches exactly
  one other file's nested declaration. A bodyless re-declaration stays a
  separate top-level entity.
- A relation's *source* must be declared (or anchored) in the file that writes
  it; only its *target* may resolve to another file in the same view.
- Rooted names such as ``::X`` never anchor.
- Re-nesting changes the UID, so the Bazel-versus-diagram check reports the
  resulting mismatch.

Other views
-----------

The same split works in every other view. Each view is resolved as its own
group, so a view cannot refer to an element that only another view declares.

- **Class diagrams** (``public_api``, ``internal_api``): an overview nests a
  class without a body, a detail file declares it with its members. Write the
  ``class`` keyword in every file. Matching declarations merge and their members
  are united.
- **Sequence diagrams** (``dynamic``): a participant is flat, its name is its
  full path. One file declares the participants (the *cast*), the scenario files
  use only the aliases and an ``activate`` so they are detected as sequence
  diagrams. Activation, destruction and ``ref over`` remain file-local.
- **Activity diagrams** have no names to share.

The sample SEooC splits its ``dynamic`` view this way:

.. tab-set::
   :sync-group: cast

   .. tab-item:: Cast
      :sync: cast

      .. literalinclude:: ../../../examples/seooc/design/dynamic_cast.puml
         :language: text
         :caption: dynamic_cast.puml
         :start-at: @startuml

   .. tab-item:: Scenario
      :sync: scenario

      .. literalinclude:: ../../../examples/seooc/design/dynamic_design.puml
         :language: text
         :caption: dynamic_design.puml
         :start-at: @startuml

``unit_design`` resolves its static and dynamic views in the same way, see
:doc:`../../unit_design/structuring`. It does not support ``.iuml`` fragments.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` One file holds all children
  of each parent.
- :octicon:`check-circle-fill;1em;sd-text-success` Detail declarations repeat
  name, element type and stereotype of the overview.
- :octicon:`check-circle-fill;1em;sd-text-success` Every class diagram file has
  the ``class`` keyword.
- :octicon:`check-circle-fill;1em;sd-text-success` All files are passed to the
  same view attribute.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Conflicting declarations
     - Files declare the same element with a different type, stereotype or
       member.
   * - Single home
     - Two files each declare a different, incomplete subset of the children of
       one parent, and no file holds all of them.
   * - Ambiguous anchoring
     - A detail matches a declaration under more than one parent, or anchoring
       is cyclic.
   * - Ambiguous cross-file target
     - A relation target resolves to more than one file.

See the :doc:`component model validator <../../../development/validator_specs/component_model>`.

Rule reference
--------------

- :bzl:obj:`architectural_design`
- :bzl:obj:`unit`
- :bzl:obj:`component`
