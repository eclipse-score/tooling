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

Build Flow and Diagram Tools
============================

Build Flow
----------

The diagram below shows how input files flow through the Bazel rules to
produce the final outputs.

.. uml:: ../_assets/seooc_flow.puml
   :align: center
   :alt: SEooC build flow
   :width: 90%

Diagram Actions
---------------

``DiagramRender``
   One per view of ``architectural_design`` and ``unit_design``, and one for the FTA diagrams of
   ``safety_analysis``. Draws each ``.puml`` with hermetic PlantUML and Graphviz. Its inputs are
   the diagrams and includes of the view (of the whole design for ``unit_design``, whose views
   share one layout), so only a changed diagram, include or tool redraws it. It resolves
   ``!include`` in a tree laid out as the docs tree. ``clickable_plantuml`` embeds the SVG in the
   Sphinx action. For an FTA the assembler first writes a copy with the ``url of`` links
   and the action draws that copy. A rejected diagram fails at ``release`` maturity; at ``development`` maturity
   PlantUML's error SVG is embedded and the warning is recorded in SARIF.

Design Rationale
----------------

1. **Two-Tier Architecture** — Generic ``sphinx_module`` for flexibility; specialised artifact rules for safety-critical work products
2. **Dependency Management** — Automatic cross-referencing and HTML merging across modules
3. **Standardisation** — ``dependable_element`` enforces a consistent structure for all safety documentation
4. **Traceability** — Sphinx-needs integration enables bidirectional traceability
5. **Automation** — Index generation, symlinking, and ``conf.py`` management are automatic
6. **Build System Integration** — Bazel ensures reproducible, cacheable documentation builds

Reference implementation: `examples/seooc <https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score/examples/seooc>`_ in the tooling repository.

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

Graphviz comes directly from the docs runtime sysroot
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
``os.chdir()``).  See :doc:`tooling_architecture` §"Hermetic tool path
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
PlantUML diagrams.  PlantUML falls back to Smetana without reporting it when
``dot`` does not run, so Sphinx and ``DiagramRender`` fail the build instead
(``check_graphviz_dot``).
