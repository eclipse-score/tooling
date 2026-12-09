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

Sphinx Integration
==================

The documentation of a dependable element is built with Sphinx from the
generated ``<name>_rst`` sources. ``rules_score`` supplies a working Sphinx
toolchain and merges documentation from dependencies into the resulting site.
Most projects can use the defaults; customize the toolchain or site only when
needed.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Documentation is delivered evidence. Its build must be reproducible and
      can need project-specific extensions or a theme.

   .. grid-item-card:: :octicon:`tools;1em` How

      Use the default toolchain, extend or replace its dependencies, and
      configure the generated site.

   .. grid-item-card:: :octicon:`verified;1em` Result

      A documentation site that builds with Bazel, includes dependency pages
      and identifies the ``score_tooling`` version used to generate it.

Concepts
--------

Sphinx build
~~~~~~~~~~~~

The ``dependable_element`` target builds the generated ``<name>_rst`` sources
with the Sphinx toolchain. ``score_tooling`` registers a default toolchain that
supports sphinx-needs, TRLC and PlantUML, so a project can build its
documentation without registering a toolchain of its own.

``sphinx_module`` and ``dependable_element`` targets use ``deps`` to assemble
their HTML output. The resulting site contains the element's pages and its
dependency documentation. See :doc:`documentation/output` for the output
layout and version information.

Customization
~~~~~~~~~~~~~

Register a custom toolchain only when the default dependency set needs extra
Sphinx extensions, a different theme, or a full replacement. Bazel selects a
toolchain registered by the root module ahead of the default from
``score_tooling``. See :doc:`documentation/toolchain` for setup and
:doc:`documentation/site` for site options.

Workflow
--------

.. steps::

   .. step:: Start with the default toolchain

      Build the generated documentation without adding Sphinx dependencies or
      toolchain configuration.

   .. step:: Extend or replace the toolchain

      Add extensions to the default dependency set, replace it when packages
      conflict, or assemble a toolchain directly.
      → :doc:`documentation/toolchain`

   .. step:: Configure the generated site

      Choose a theme, version switcher, edit links, search and optional
      ``llms.txt`` output.
      → :doc:`documentation/site`

   .. step:: Check assembled output

      Review version identification and how dependency documentation is merged.
      → :doc:`documentation/output`

.. _rule-toolchain-configuration:

Toolchain setup details
-----------------------

The default setup needs no configuration. For custom Sphinx dependencies and
registration, see :doc:`documentation/toolchain`.

.. toctree::
   :hidden:
   :maxdepth: 1

   documentation/toolchain
   documentation/site
   documentation/output

Rule reference
--------------

- :bzl:obj:`score_sphinx_toolchain`
- :bzl:obj:`sphinx_toolchain`
