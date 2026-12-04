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

Integration Guide
=================

Build Flow
----------

The diagram below shows how input files flow through the Bazel rules to
produce the final outputs.

.. uml:: ../_assets/seooc_flow.puml
   :align: center
   :alt: SEooC build flow
   :width: 90%

Tooling Version in Reports
--------------------------

The generated ``dependable_element`` landing page identifies the resolved
``score_tooling`` module version automatically. For the normal integration:

.. code-block:: python

   bazel_dep(name = "score_tooling", version = "3.0.2")

the report displays ``Generated with score_tooling version 3.0.2``, unless
Bazel dependency resolution selects a newer version. The same
information is retained when embedding the generated ``<name>_rst`` sources
in another Sphinx build.

This identifies the Bazel module version, not a Git revision. Unversioned
modules display ``unavailable (unversioned module)``. Git, archive and local
override identification are not supported with respect
to version-representation in reports.

.. _rule-toolchain-configuration:

Toolchain Setup
---------------

``rules_score`` ships a default Sphinx toolchain, registered by ``score_tooling``'s
own ``MODULE.bazel``. **You need nothing to get a working Sphinx build** — plain
sphinx-needs, TRLC and PlantUML documentation builds out of the box for any
module that depends on ``score_tooling``, with no toolchain setup at all.

Registering your own toolchain is only needed when you want **additional**
Sphinx extensions (e.g. Breathe for Doxygen, a custom theme) that the default
doesn't carry. Because Bazel resolves toolchains from the root module first,
a toolchain registered by your own ``MODULE.bazel`` always wins over
``score_tooling``'s default — no special opt-out required.

Adding extensions
~~~~~~~~~~~~~~~~~

Use the ``score_sphinx_toolchain`` macro to extend the default dependency set
instead of reproducing it:

**MODULE.bazel:**

.. code-block:: python

   bazel_dep(name = "score_tooling", version = "3.0.2")

   # Dependency providing your custom Sphinx extension
   bazel_dep(name = "score_docs_as_code", version = "3.0.1", dev_dependency = True)

   register_toolchains("//:my_toolchain")

**BUILD:**

.. code-block:: python

   load("@score_tooling//bazel/rules/rules_score:sphinx_toolchain.bzl", "score_sphinx_toolchain")

   score_sphinx_toolchain(
       name = "my_toolchain",
       extra_deps = [
           "@score_docs_as_code//src/extensions/score_sphinx_bundle",
       ],
   )

This emits ``my_toolchain_binary`` (the Sphinx build binary: the shared
defaults plus ``extra_deps``), ``my_toolchain_info`` (the ``sphinx_toolchain``
target) and ``my_toolchain`` (the ``toolchain()`` itself) — register the last
one.

Diagnosing which toolchain won
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

.. code-block:: shell

   bazel cquery --toolchain_resolution_debug='.*rules_score.*' //:my_target

Look for the ``Selected ... toolchain`` line under
``@score_tooling//bazel/rules/rules_score:toolchain_type``.

Replacing the dependency set entirely
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

If your extensions conflict with the shared defaults — e.g. a different pip
hub pinning an incompatible version of a shared package — pass ``deps``
instead of ``extra_deps`` to bypass ``sphinx_base_deps`` entirely and supply
the full list yourself:

.. code-block:: python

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

``extra_deps`` and ``deps`` are mutually exclusive — passing both fails at
load time.

With the default template, a ``deps`` list without ``score_theme`` builds with
the Read the Docs theme and the Sphinx search; ``sphinx_rtd_theme`` must be in
the list then. ``score_llms_txt`` needs ``sphinx_llms_txt`` in the list.

**score_sphinx_toolchain parameters:**

- ``name`` — name of the emitted ``toolchain()`` target (mandatory)
- ``extra_deps`` — extend mode: extra deps added on top of the shared default set (optional; default: ``[]``)
- ``deps`` — replace mode: exact dep list, bypassing the shared defaults (optional; default: not set)
- ``extra_data`` — extra data files/targets for the Sphinx build binary (optional; default: ``[]``)
- ``conf_template`` — Label to ``conf.py`` template (optional; default: ``@score_tooling//bazel/rules/rules_score:templates/conf.template.py``)
- ``package_collisions`` — forwarded to the generated ``py_binary`` (optional; default: ``"warning"``)
- any other keyword argument (e.g. ``visibility``, ``exec_compatible_with``, ``target_compatible_with``) is forwarded to the ``toolchain()`` target

HTML theme
~~~~~~~~~~

The default ``conf.py`` template loads the ``score_theme`` extension
(``pydata-sphinx-theme`` with the S-CORE styling and sphinx-needs layouts). A
custom template opts in the same way:

.. code-block:: python

   extensions = ["sphinx_needs", "score_theme"]

Values set in ``conf.py`` take precedence. ``-Dhtml_theme=sphinx_rtd_theme``
selects the Read the Docs theme instead: it keeps the Sphinx search and gets
the navigation defaults and the diagram viewer, but not the S-CORE styling or
Pagefind. Any other ``html_theme`` disables the styling.

With ``sphinxcontrib.plantuml`` loaded, each diagram rendered as ``svg_obj`` or
``svg`` gets a toolbar to zoom, show it fullscreen or open it in a new tab. Wide
diagrams start shrunk to the page width. When served over HTTP, Ctrl+wheel also
zooms, dragging pans and a double click switches between fit and original size.

``score_theme`` replaces the Sphinx search (``searchindex.js``,
``search.html``) with `Pagefind <https://pagefind.app>`_. The merge step of
``sphinx_module`` indexes the merged site, dependencies included, into
``_pagefind/``; a failed indexing fails the build. Results show up while typing
in the search dialog (Ctrl+K). The search needs the site to be served over HTTP.
Separately built Pagefind sites published below the site root are searched as
well when listed in ``score_search_merge_indexes``; missing ones are skipped:

.. code-block:: python

   extra_opts = ["-Dscore_search_merge_indexes=examples/a,examples/b"]

``-Dscore_llms_txt=1`` loads ``sphinx_llms_txt`` for the HTML pass and
publishes ``llms.txt`` (page index) and ``llms-full.txt`` (all sources) with
relative links to the copied page sources (``html_copy_source`` must stay on);
it is off by default. The GitHub icon links to the S-CORE
organization; ``html_theme_options.github_url`` points it to the module's
repository:

.. code-block:: python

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

Assembling a toolchain by hand
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

For cases the macro doesn't fit, use the underlying ``sphinx_toolchain`` rule
directly — it only bundles a Sphinx binary and a ``conf.py`` template into the
provider the rules consume; you own the ``py_binary`` and ``toolchain()``:

.. code-block:: python

   load("@aspect_rules_py//py:defs.bzl", "py_binary")
   load("@score_tooling//bazel/rules/rules_score:sphinx_toolchain.bzl", "sphinx_toolchain")

   py_binary(
       name = "score_build",
       srcs = ["@score_tooling//bazel/rules/rules_score:src/sphinx_wrapper.py"],
       main = "@score_tooling//bazel/rules/rules_score:src/sphinx_wrapper.py",
       visibility = ["//visibility:public"],
       deps = [
           "@score_tooling//bazel/rules/rules_score:sphinx_base_deps",
           "@score_docs_as_code//src/extensions/score_sphinx_bundle",
       ],
   )

   sphinx_toolchain(
       name = "score_sphinx_toolchain",
       sphinx = ":score_build",
   )

   toolchain(
       name = "my_toolchain",
       toolchain = ":score_sphinx_toolchain",
       toolchain_type = "@score_tooling//bazel/rules/rules_score:toolchain_type",
       visibility = ["//visibility:public"],
   )

**sphinx_toolchain parameters:**

- ``sphinx`` — Label to the Sphinx build binary (optional; default: ``@score_tooling//bazel/rules/rules_score:raw_build``)
- ``conf_template`` — Label to ``conf.py`` template (optional; default: ``@score_tooling//bazel/rules/rules_score:templates/conf.template.py``)

The HTML-merge tool used to combine dependency HTML trees is a fixed,
private implementation detail of ``sphinx_module`` — it is not part of
``SphinxInfo`` and cannot be overridden.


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


Complete Example
----------------

.. code-block:: python

   load("@score_tooling//bazel/rules/rules_score:rules_score.bzl",
        "architectural_design", "assumed_system_requirements",
        "assumptions_of_use", "component", "component_requirements",
        "dependability_analysis", "dependable_element", "failure_modes",
        "fault_trees", "feature_requirements", "safety_analysis", "unit")

   # Requirements
   assumed_system_requirements(name = "sys_req", srcs = ["docs/sys_req.trlc"])
   feature_requirements(name = "features", srcs = ["docs/features.trlc"],
                        deps = [":sys_req"])
   component_requirements(name = "reqs", srcs = ["docs/reqs.trlc"],
                          deps = [":features"])
   assumptions_of_use(name = "aous", srcs = ["docs/aous.trlc"])

   # Architecture
   architectural_design(name = "arch",
                        package = "my_arch_api",
                        static = ["docs/arch.puml"],
                        dynamic = ["docs/sequence.puml"],
                        public_api = ["docs/public_api.puml"])

   # Safety analysis
   failure_modes(name = "my_failure_modes", srcs = ["docs/failures.trlc"],
                 deps = [":arch"])
   fault_trees(name = "my_fault_trees",
        srcs = ["docs/fta.puml"],
        deps = [":my_failure_modes"])
   safety_analysis(name = "my_safety_analysis",
        assessments     = ["docs/assessments.trlc"],
        failure_modes   = [":my_failure_modes"],
        fault_trees     = ":my_fault_trees",
        safety_measures = [":aous"])
   dependability_analysis(name = "analysis", safety_analysis = [":my_safety_analysis"])

   # Implementation
   cc_library(name = "kvs_lib", srcs = ["kvs.cpp"], hdrs = ["kvs.h"])
   cc_test(name = "kvs_test", srcs = ["kvs_test.cpp"], deps = [":kvs_lib"])

   # Structure
   unit(name = "kvs_unit", unit_design = [":kvs_unit_design"],
        implementation = [":kvs_lib"], tests = [":kvs_test"])
   component(name = "kvs_component", requirements = [":reqs"],
             components = [":kvs_unit"], tests = [])

   # SEooC
   dependable_element(
       name                   = "persistency_kvs",
       integrity_level        = "B",
       requirements           = [":reqs"],
       architectural_design   = [":arch"],
       dependability_analysis = [":analysis"],
       components             = [":kvs_component"],
       tests                  = [],
       deps                   = ["@score_process//:score_process_module"],
   )

Build and test:

.. code-block:: bash

   bazel build //:persistency_kvs
   bazel test  //:persistency_kvs
   # HTML output: bazel-bin/persistency_kvs/html/


Design Rationale
----------------

1. **Two-Tier Architecture** — Generic ``sphinx_module`` for flexibility; specialised artifact rules for safety-critical work products
2. **Dependency Management** — Automatic cross-referencing and HTML merging across modules
3. **Standardisation** — ``dependable_element`` enforces a consistent structure for all safety documentation
4. **Traceability** — Sphinx-needs integration enables bidirectional traceability
5. **Automation** — Index generation, symlinking, and ``conf.py`` management are automatic
6. **Build System Integration** — Bazel ensures reproducible, cacheable documentation builds

Reference implementation: `examples/seooc <https://github.com/eclipse-score/score-tooling/tree/main/bazel/rules/rules_score/examples/seooc>`_ in the score-tooling repository.

Staged Layout of ``architectural_design`` Output
--------------------------------------------------

A ``dependable_element`` stages each of its ``architectural_design`` dependencies
under that dependency's **label path** ``<repo>/<package>/<target name>``, where
``<repo>`` is ``_main`` for the main repository and the module name (without
version) for an external Bazel module. Repositories generated by a module
extension keep their full canonical repository name:

.. code-block:: text

   architectural_design/<repo>/<package>/<architectural_design target name>/<view>/...

This shape does not depend on how many ``architectural_design`` labels are
attached, so published HTML URLs stay stable as the element grows. The same
``<repo>/<package>/<target name>/`` prefix is applied to every other
artifact-type attribute (``assumptions_of_use``, ``dependability_analysis``,
``checklists``, ``glossary``, and the requirements attributes).

Targets from different packages may therefore share a target name. The build
fails with an error only if two files of one label resolve to the same relative
path.

Staged Layout of Units and Components
-------------------------------------

A ``dependable_element`` stages every unit and component into its own directory
named after the label path. The page title is the full label, for example
``//pkg:my_unit``:

.. code-block:: text

   units/<label path>/index.rst              unit page (published as units/<label path>/index.html)
   units/<label path>/<diagram>.puml         design diagrams and images, staged next to the unit page
   units/<label path>/<design>.rst.inc       design fragments, included into the unit page
   components/<label path>/index.rst         component page
   components/<label path>/requirements/...  component requirements

Same-named units, components and design files of different labels therefore
never collide. The build fails, naming both files, if two design diagrams or
images of one unit share a basename, and it fails if two unit labels map to the
same label path. All links between generated pages are relative, so a
dependable element can be embedded into another Sphinx tree through its
``<name>_rst`` library.

---

.. _sphinx-hermetic-tool-setup:

Hermetic Diagram Tools (Graphviz and PlantUML)
----------------------------------------------

The Sphinx HTML action shells out to two diagram tools at **runtime** (inside
Bazel actions): ``dot`` from Graphviz and PlantUML.  Both are hermetic —
i.e.\ no host installation required.  The two tools use different
delivery mechanisms, described below.

Graphviz / ``dot``
~~~~~~~~~~~~~~~~~~

**Source and packaging**

Graphviz now comes directly from the docs runtime sysroot
(``@docs_runtime//:flat``), built with ``rules_distroless`` from the
``apt.install(dependency_set = "docs_runtime", ...)`` tag in ``//MODULE.bazel``.
The Sphinx action does not call ``dot`` directly; it uses
``//third_party/docs_runtime:dot`` — an ``exec_in_sysroot`` wrapper that
unpacks the sysroot archive and runs ``/usr/bin/dot`` inside it through
``fakechroot``.

**Where the files land (execroot-relative paths)**

.. code-block:: text

   bazel-bin/third_party/docs_runtime/dot          ← GRAPHVIZ_DOT env var
   bazel-bin/third_party/docs_runtime/dot_sysroot/ ← unpacked docs_runtime rootfs
     usr/bin/dot
     usr/lib/graphviz/...
     usr/bin/fakechroot

**Wiring into the Sphinx action**

The Bazel rule sets one variable:

.. list-table::
   :widths: 30 70
   :header-rows: 1

   * - Env var
     - Content
   * - ``GRAPHVIZ_DOT``
     - Path to the ``dot`` binary

The value points to the hermetic wrapper executable.  The wrapper resolves and
executes graphviz from the sysroot itself, so no custom ``LD_LIBRARY_PATH`` /
``GVBINDIR`` wiring is required in the Sphinx action.

**Resolving paths in conf.py**

``GRAPHVIZ_DOT`` is set as an *execroot-relative* path.  Because Sphinx changes
the process working directory during the build, it would break if used as-is.
``conf.template.py`` converts it to a stable absolute path with a single
``os.path.abspath()`` call at **module import time**, when Bazel guarantees the
action's cwd still equals the execroot (before Sphinx performs any
``os.chdir()``).  See :doc:`../development/tooling_architecture` §"Hermetic tool path
resolution" for the full rationale.

PlantUML
~~~~~~~~

**Source and packaging**

PlantUML is fetched from **Maven Central** via ``rules_jvm_external``
(declared in ``MODULE.bazel``).  It is wrapped as a ``java_binary`` at
``//third_party/plantuml:plantuml`` in ``third_party/plantuml/BUILD``.

The ``sphinx_module`` rule passes the target as an action **tool**
(``attr.label(executable = True, cfg = "exec")``), exactly like the hermetic
graphviz dot.  It is not a runfile of the sphinx-build binary.

**Wiring into the Sphinx action**

The Bazel rule sets one variable (mirroring ``GRAPHVIZ_DOT``):

.. list-table::
   :widths: 30 70
   :header-rows: 1

   * - Env var
     - Content
   * - ``PLANTUML_BIN``
     - Execroot-relative path to the ``plantuml`` ``java_binary`` launcher

``PLANTUML_BIN_RLOC`` (the ``short_path`` rlocation key) is also set, but is
used only for diagnostic logging.

**Resolving the path in conf.py**

``PLANTUML_BIN`` is an *execroot-relative* path.  As with ``GRAPHVIZ_DOT``,
``conf.template.py`` converts it to an absolute path with a single
``os.path.abspath()`` call — Bazel guarantees the action's cwd equals the
execroot when ``conf.py`` is imported, before Sphinx performs any
``os.chdir()``.

**Connecting PlantUML to Graphviz**

Once both paths are resolved, ``conf.template.py`` assembles the PlantUML
command:

.. code-block:: python

   plantuml = f"{plantuml_path} -graphvizdot {graphviz_dot}"

The ``-graphvizdot`` flag makes PlantUML use the hermetic ``dot`` binary for
diagram layout instead of its bundled Java port (Smetana).  This ensures the
graphviz version is identical for both ``sphinx.ext.graphviz`` directives and
PlantUML diagrams.  There is no Smetana fallback: the hermetic dot is the
single rendering path.
