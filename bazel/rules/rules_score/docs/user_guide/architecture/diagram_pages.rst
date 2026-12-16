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

This page is about the plumbing that turns diagrams into HTML. You need it only
to add prose around diagrams or to change the navigation; the checks do not
depend on it.

A *diagram page* is the Sphinx page on which a diagram is rendered. The view
attributes of ``architectural_design`` are flat lists of ``.puml`` files, so the
build generates the pages and the navigation for them. You can add your own
prose next to the diagrams.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A bare diagram lacks context. Rationale, assumptions and navigation make
      the design readable in the rendered documentation.

   .. grid-item-card:: :octicon:`tools;1em` How

      Pass ``.rst`` or ``.md`` files in the same view attribute as the
      diagrams. Their file stem decides whether they add, replace or introduce
      pages.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Every diagram is reachable from the ``dependable_element`` page, with
      authored context around it and without hand-written toctrees.

Generated pages and navigation
------------------------------

Each view (``static``, ``dynamic``, ``public_api``, ``internal_api``) is just a
flat list of ``.puml`` files, but Sphinx needs an actual page to
put every diagram on, plus a place in the sidebar to reach it from.
``architectural_design`` builds that structure automatically:

- Every diagram gets an auto-generated wrapper page — a ``.rst`` file
  containing a single ``.. uml::`` directive — named after the diagram's own
  file stem (``foo.puml`` → page ``foo``).
- Every directory that contains at least one diagram or authored page gets a
  generated ``index.rst`` listing that directory's pages and its
  subdirectories, mirroring the on-disk layout of the files you passed to
  ``static``/``dynamic``/``public_api``/``internal_api``. Nesting is
  unlimited. The listing is a card per entry, with an icon and a badge:
  ``Diagram``, ``Page`` for an authored page, or the page count of a
  subdirectory. The same entries form a hidden ``toctree``, so the sidebar
  shows the real page titles. The view's root index starts with a one-line
  summary of the view, unless an authored ``index.rst``/``index.md`` brings
  its own introduction.
- Directory levels that hold nothing of their own and lead to a single
  subdirectory are skipped, so a diagram at ``foo/bar/baz.puml`` is reached
  through one ``foo/bar/index.rst`` rather than a chain of navigation pages
  that each contain a single link. A view consisting of one page and nothing
  else gets no generated index at all; that page becomes the view's root.
- The view's top-level (root) index is the single toctree entry surfaced on
  the enclosing ``dependable_element`` page for that view.

Authoring pages alongside diagrams
----------------------------------

A generated wrapper page is only a placeholder; real prose belongs alongside
your ``.puml`` files, passed in the same view attribute. What happens depends
on the file's stem relative to the diagrams already in that directory:

.. list-table::
   :header-rows: 1

   * - You add
     - Effect
     - When to use it
   * - ``<stem>.rst``/``.md`` with no matching ``<stem>.puml`` in the same
       directory
     - **Standalone page** — an ordinary extra entry in that directory's
       toctree.
     - Prose that isn't about one specific diagram — design rationale, an
       overview, background context.
   * - ``<stem>.rst``/``.md`` next to a same-stem ``<stem>.puml``
     - **Override** — replaces that diagram's generated wrapper page
       outright. The ``.puml`` is still staged as a sibling, so your page can
       embed it with its own ``.. uml:: <stem>.puml``.
     - You want narrative directly around one specific diagram instead of it
       rendering bare.
   * - ``index.rst``/``index.md``
     - **Compose** — your content is rendered *above* the generated
       directory-level cards and toctree, which are otherwise left untouched (every
       diagram in that directory keeps its navigation entry). An ``index.rst``
       title becomes the index page's title; an ``index.md`` title is a heading
       below the generated one.
     - A directory-level introduction that must not hide any diagram from
       the navigation.

A ``.puml`` file whose own stem is literally ``index`` is
rejected at analysis time — that stem is reserved for the directory's
generated navigation page; name the diagram something else.

Two files that would stage at the same relative path (for example both a
``.rst`` and a ``.md`` for the same stem) also fail the build, with a message
naming both conflicting sources, instead of surfacing a raw Bazel
action-conflict error.

See ``examples/seooc/design`` for a working demonstration: ``index.md``
composes an introduction above the static view's root navigation, and
``public_api.rst`` overrides the generated wrapper for ``public_api.puml``.

.. _rst-and-markdown-wrappers:

RST and Markdown wrappers
-------------------------

When you want to combine a diagram with text, create an RST or Markdown file that embeds the diagram using the ``.. uml::`` directive (RST) or the MyST equivalent.

**RST wrapper example:**

.. code-block:: rst

    Static Architecture
    -------------------

    The following diagram shows the component structure of MySeooc.

    .. uml:: MySeooc_StaticDesign.puml

Name the wrapper like the diagram (same stem, different extension) and include both in the same Bazel list — the build needs both:

.. code-block:: starlark

    architectural_design(
        name   = "my_arch",
        static = [
            "MySeooc_StaticDesign.rst",   # wrapper with prose
            "MySeooc_StaticDesign.puml",  # diagram referenced by the wrapper
        ],
    )

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` A wrapper page is listed
  together with every ``.puml`` it embeds.
- :octicon:`check-circle-fill;1em;sd-text-success` No diagram is named
  ``index.puml``.
- :octicon:`check-circle-fill;1em;sd-text-success` No two files stage at the
  same path.

Get the diagrams without building the docs
------------------------------------------

.. code-block:: bash

   bazel build //path:my_design --output_groups=score_svg

The SVGs lie in ``bazel-bin/path/my_design_svg/<view>/``. They carry no links, and an
``arch-ref`` text in them looks linked without a target. At ``release`` maturity, a diagram
PlantUML rejects fails this build. At ``development`` maturity, PlantUML's error SVG is
preserved and a ``plantuml.syntax`` finding is emitted. Collect it with
``bazel build --output_groups=sarif //path:my_design``. A diagram only Sphinx can draw
(``<img>``, ``%date``, remote includes) has an empty SVG. ``unit_design`` has the same output
group and also supports the ``maturity`` attribute.

PlantUML 1.2026.10 (``plantuml-asl``)
-------------------------------------

The rules use ``plantuml-asl`` 1.2026.10. Diagrams written for older versions may need changes:

- No LaTeX math, no ELK layout and no silent fall back to Smetana.
- ``package a::b`` followed by ``{`` on the next line is rejected.
- A link comes from the entity or message PlantUML names. A short alias that two elements share
  gets no link and a warning, where ``url of`` picked one. A message that shares its
  line number with a message of an included file loses its link.

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Reserved stem
     - A diagram is named ``index.puml``.
   * - Staging conflict
     - Two files stage at the same relative path, for example a ``.rst`` and a
       ``.md`` of the same stem. The message names both sources.

Rule reference
--------------

- :bzl:obj:`architectural_design`
