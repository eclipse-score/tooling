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

Writing Documentation
=====================

One page, one reader, one job. Give each fact one home; link elsewhere.
Prefer generated references and tested ``literalinclude`` examples over copies.

Use cards to help readers choose, steps to move them forward and tabs to compare
options. Put edge cases in dropdowns. Keep the main path short.

Examples
--------

Quote working code; never paste a copy that nothing builds.

- Take snippets from the example modules with ``literalinclude`` and
  ``:start-at:``/``:end-at:``/``:end-before:`` selectors, so a change to the
  example shows up in the docs or breaks the docs build.
- Show a diagram as a ``tab-set`` with a *Rendered* tab (``.. uml::`` of the
  example ``.puml``) and a *PlantUML* tab (``literalinclude`` of the same
  file). Show requirements, AoUs and failure modes as *TRLC* and *BUILD* tabs.
- Use ``:sync-group:``/``:sync:`` so tabs of the same kind switch together on
  a page.
- ``examples/minimal`` is staged through ``minimal_example_srcs``. The other
  examples are separate modules and are staged by the ``example_sources``
  repository rule in the root ``MODULE.bazel`` under ``docs/examples/<name>/``;
  add a file or directory there to quote it. ``BUILD`` files are staged as
  ``BUILD.txt`` (``:language: starlark``); ``.rst`` and ``.md`` files are not
  staged.
- Write a snippet by hand only when it is an excerpt that no example contains;
  keep it a ``code-block`` with the right language (``starlark`` for BUILD,
  ``shell`` for commands).

Starlark Docstrings
-------------------

Starlark docstrings: summary, blank line, Markdown body, then ``Args:`` last.
Start each parameter description with a ``{type}`` role; use fenced examples.
Document real parameters only; describe ``**kwargs`` by that name.

The API pages are generated from the public Starlark entry points. Set
``score_bzl_domain`` to enable the Starlark domain and MyST field lists in
another Sphinx build.
