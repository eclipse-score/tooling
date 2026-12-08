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

Documentation Output
====================

Tooling version in reports
--------------------------

The generated ``dependable_element`` landing page identifies the resolved
``score_tooling`` module version automatically. For the normal integration:

.. code-block:: starlark

   bazel_dep(name = "score_tooling", version = "<version>")

The report displays ``Generated with score_tooling version <version>``, unless
Bazel dependency resolution selects a newer version. The same information is
retained when embedding the generated ``<name>_rst`` sources in another Sphinx
build.

This identifies the Bazel module version, not a Git revision. Unversioned
modules display ``unavailable (unversioned module)``. Modules from Git, archive
or local overrides are not identified.

Cross-module dependencies
-------------------------

``sphinx_module`` and ``dependable_element`` targets reference each other via
``deps`` to produce merged HTML output:

.. code-block:: text

   <name>/html/
   ├── index.html
   ├── _static/
   ├── dependency1/     ← merged from first dep
   └── dependency2/     ← merged from second dep

The HTML-merge tool used to combine dependency trees is a fixed private
implementation detail of ``sphinx_module``. It is not part of ``SphinxInfo``
and cannot be overridden.

Examples
--------

Explore complete, runnable projects in the
:doc:`examples gallery <../../getting_started/examples>`.
