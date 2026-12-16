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

HTML Rendering
==============

This page is about the plumbing that turns the unit design into HTML. You need
it only to show the diagrams on the unit page and to add prose around them; the
checks do not depend on it.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A bare diagram lacks context. Rationale and assumptions make the design
      readable in the rendered documentation.

   .. grid-item-card:: :octicon:`tools;1em` How

      Write an ``.rst`` or ``.md`` wrapper that embeds the diagram and pass it
      to ``unit_design`` together with the ``.puml`` file.

   .. grid-item-card:: :octicon:`verified;1em` Result

      The design appears on the page of its unit, between the unit title and
      its implementation and tests.

The unit page
-------------

Every ``unit`` has one page. It is titled with the target name, shows the label
below it and has the sections *Unit Design*, *Implementation* and *Tests*. The
``.rst`` and ``.md`` files of ``unit_design`` are included into the *Unit
Design* section; the other files are staged next to the page so that the
wrappers can refer to them.

*Implementation* shows each implementation target with its language, its source
files and its headers, the ``hdrs`` and ``textual_hdrs`` of a ``cc_library``,
as a list of paths. *Tests* lists the test cases of the unit, each as a collapsed dropdown: the requirements
the test case traces to, and its Given/When/Then and test specification. The instances of a
parameterized or typed test (``Prefix/Suite:Test/*``) share one dropdown with their count if
all of them verify the same; if one differs, all are listed one by one. The instance names of a
shared dropdown are not searchable. The
list is generated from the same ``gtest.lobster`` as the traceability report. It shows
no results, because the page is built from a run of the test executables
during the build; ``bazel test`` on the test targets tells whether they pass.

.. important::

   A ``.puml`` file alone is parsed and checked, but **not shown**. Embed it in
   a wrapper to render it on the unit page.

Wrapper pages
-------------

A wrapper combines prose with the diagram. As it is included into the unit page
and not a page of its own, two rules apply:

- Start the title with a heading character that the unit page has not used yet.
  The page uses ``=`` for the title and ``-`` for its sections, so use ``^``.
  Another character would clash with the unit page.
- Refer to diagrams and images by file name; they are staged beside the unit
  page. When two files share a name, use the path below the directory that
  all design files have in common.

.. code-block:: rst

    Unit 1 Class Design
    ^^^^^^^^^^^^^^^^^^^

    ``unit_1`` implements ``Foo``, which exposes the ``GetNumber`` and
    ``SetNumber`` accessors.

    .. uml:: unit_1_class_diagram.puml
       :align: center
       :alt: Unit 1 Class Diagram

List the wrapper *and* every file it embeds in the same view of ``unit_design``,
here ``static``:

.. literalinclude:: ../../examples/seooc/unit_1/docs/BUILD.txt
   :language: starlark
   :start-at: unit_design(

Markdown wrappers work the same way, with the MyST equivalent of the directive.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` A wrapper is listed together
  with every ``.puml`` it embeds.
- :octicon:`check-circle-fill;1em;sd-text-success` The title of a wrapper uses
  ``^``.
- :octicon:`check-circle-fill;1em;sd-text-success` Diagrams and images are
  referenced by file name.
- :octicon:`check-circle-fill;1em;sd-text-success` No two assets of one unit
  share a file name.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Staging conflict
     - Two files stage at the same path, for example two assets with the same
       file name. The message names the unit and both sources.

Rule reference
--------------

``unit_design`` accepts ``maturity = "release"`` (default) or
``maturity = "development"``. At development maturity, PlantUML rejections
produce an embedded error SVG, warning and SARIF finding instead of failing
the docs build.

- :bzl:obj:`unit_design`
- :bzl:obj:`unit`
