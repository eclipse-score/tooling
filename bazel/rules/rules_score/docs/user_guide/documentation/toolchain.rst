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

Toolchain Setup
===============

``rules_score`` ships a default Sphinx toolchain, registered by
``score_tooling``'s ``MODULE.bazel``. It builds sphinx-needs, TRLC and PlantUML
documentation without project-specific setup.

.. _documentation-default-toolchain:

Use the default
---------------

Use the registered default as is when its Sphinx dependencies are sufficient.
No toolchain setup is required for a module that depends on ``score_tooling``.

Extend the default
------------------

Use ``score_sphinx_toolchain`` to add extensions without reproducing the
default dependency set:

**MODULE.bazel:**

.. code-block:: starlark

   bazel_dep(name = "score_tooling", version = "<version>")

   # Dependency providing your custom Sphinx extension
   bazel_dep(name = "score_docs_as_code", version = "3.0.1", dev_dependency = True)

   register_toolchains("//:my_toolchain")

**BUILD:**

.. code-block:: starlark

   load("@score_tooling//bazel/rules/rules_score:sphinx_toolchain.bzl", "score_sphinx_toolchain")

   score_sphinx_toolchain(
       name = "my_toolchain",
       extra_deps = [
           "@score_docs_as_code//src/extensions/score_sphinx_bundle",
       ],
   )

This emits ``my_toolchain_binary`` (the Sphinx build binary: shared defaults
plus ``extra_deps``), ``my_toolchain_info`` (the ``sphinx_toolchain`` target)
and ``my_toolchain`` (the ``toolchain()`` target). Register the last one.

Diagnose toolchain selection
----------------------------

Use Bazel's toolchain resolution debug output to check which toolchain won:

.. code-block:: shell

   bazel cquery --toolchain_resolution_debug='.*rules_score.*' //:my_target

Look for the ``Selected ... toolchain`` line under
``@score_tooling//bazel/rules/rules_score:toolchain_type``.

Replace the dependency set
--------------------------

When extensions conflict with shared defaults, for example when a different
pip hub pins an incompatible version of a shared package, pass ``deps`` instead
of ``extra_deps`` and provide the full list:

.. code-block:: starlark

   score_sphinx_toolchain(
       name = "my_toolchain",
       conf_template = "//:my_conf.template.py",
       deps = [
           "@score_tooling//bazel/rules/rules_score:score_theme",
           "@score_tooling//bazel/rules/rules_score:sphinx_module_ext",
           "@my_pip_hub//sphinx:pkg",
           "@my_pip_hub//my_custom_extension:pkg",
           # ... full list; sphinx_base_deps is not included in this mode
       ],
   )

``extra_deps`` and ``deps`` are mutually exclusive; passing both fails at load
time.

With the default template, a ``deps`` list without ``score_theme`` builds with
the Read the Docs theme and Sphinx search; ``sphinx_rtd_theme`` must then be in
the list. ``score_llms_txt`` needs ``sphinx_llms_txt`` in the list.

See :bzl:obj:`score_sphinx_toolchain` for all parameters.

Assemble a toolchain directly
-----------------------------

For cases the macro does not fit, use :bzl:obj:`sphinx_toolchain` directly.
Provide your own Sphinx build binary and register a ``toolchain()`` target.
