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

Site Customization
==================

HTML theme
----------

The default ``conf.py`` template loads the ``score_theme`` extension
(``pydata-sphinx-theme`` with S-CORE styling and sphinx-needs layouts). A custom
template can opt in the same way:

.. code-block:: python

   extensions = ["sphinx_needs", "score_theme"]

Values set in ``conf.py`` take precedence. ``-Dhtml_theme=sphinx_rtd_theme``
selects the Read the Docs theme instead: it keeps Sphinx search and gets
navigation defaults and the diagram viewer, but not S-CORE styling or Pagefind.
Any other ``html_theme`` disables the styling.

For a site laid out as ``/<version>/`` or ``/<repository>/<version>/``,
``-Dscore_version_switcher=1`` enables the native version menu using the
``switcher.json`` next to the version directories. Other layouts can configure the PyData switcher
directly; the opt-in leaves an explicit switcher untouched.

``-Dscore_edit_links=1`` enables PyData edit links for pages whose staged
source is a symlink to an authored file with a path matching the page name;
generated and relocated pages get none. Without symlinked sources, edit links
are hidden. Configure the edit provider and source directory in
``html_context``.

Set ``html_theme_options.announcement`` to display an optional site banner.

To replace the S-CORE logo in all sites of a repository, export the image and
name it in ``.bazelrc``. ``logo_dark`` is optional and needs a different file
name:

.. code-block:: starlark

   exports_files(["logo.svg", "logo_dark.svg"])

.. code-block:: text

   common --@score_tooling//bazel/rules/rules_score:logo=//:logo.svg
   common --@score_tooling//bazel/rules/rules_score:logo_dark=//:logo_dark.svg

With ``sphinxcontrib.plantuml`` loaded, diagrams rendered as ``svg_obj`` or
``svg`` get a toolbar to zoom, show them fullscreen or open them in a new tab.
Wide diagrams start shrunk to page width. When served over HTTP, Ctrl+wheel
zooms, dragging pans and a double click switches between fit and original size.

Search
------

``score_theme`` replaces Sphinx search (``searchindex.js``, ``search.html``)
with `Pagefind <https://pagefind.app>`_. The ``sphinx_module`` merge step
indexes the merged site, including dependencies, into ``_pagefind/``; failed
indexing fails the build. Results appear while typing in the search dialog
(Ctrl+K). Search needs the site served over HTTP.

Separately built Pagefind sites published below the site root are searched when
listed in ``score_search_merge_indexes``. Missing sites are skipped:

.. code-block:: starlark

   extra_opts = ["-Dscore_search_merge_indexes=examples/a,examples/b"]

LLM index
---------

``-Dscore_llms_txt=1`` loads ``sphinx_llms_txt`` for the HTML pass and publishes
``llms.txt`` (page index) and ``llms-full.txt`` (all sources) with relative
links to copied page sources. Keep ``html_copy_source`` enabled. This option is
off by default.

The GitHub icon links to the repository named by the ``repository_url`` flag (see
:doc:`output`), or to the S-CORE organization without it.
``html_theme_options.github_url`` overrides it:

.. code-block:: starlark

   sphinx_module(
       name = "docs",
       srcs = glob(["**/*.rst"]),
       index = "index.rst",
       extra_opts = [
           "-Dscore_llms_txt=1",
           "-Dhtml_theme_options.github_url=https://github.com/eclipse-score/<repository>",
       ],
   )

A ``deps`` toolchain using the default template needs
``@score_tooling//bazel/rules/rules_score:score_theme`` for the theme and
``requirement("sphinx_llms_txt")`` for ``score_llms_txt``; both are part of
``sphinx_base_deps``.

Embedding a dependable element
------------------------------

Another site includes an element ``//app:app`` in one of two ways.

``deps`` merges the HTML of the element and of its dependencies into the site.
Each is built once, with its own navigation:

.. code-block:: starlark

   sphinx_module(
       name = "docs",
       testonly = True,
       srcs = glob(["**/*.rst"]),
       index = "index.rst",
       deps = ["//app:app_doc"],
   )

Link it as ```App <_main/app/app_doc/index.html>`_``.

``docs_library_deps`` embeds the sources into the site's own navigation and
renders them again. List every element to embed:

.. code-block:: starlark

   sphinx_module(
       name = "docs",
       testonly = True,
       srcs = glob(["**/*.rst"]),
       index = "index.rst",
       docs_library_deps = ["//app:app"],
   )

.. code-block:: rst

   .. toctree::

      docs/sphinx/app/index

``docs/sphinx/`` is the default of ``dependable_element(docs_prefix = ...)``.

The ``<name>_rst`` target, which embeds the sources under ``<name>_index/``, is
deprecated and removed in 4.0.0. Replace ``//app:app_rst`` with ``//app:app``
and ``app_index/index`` with ``app/index``.
