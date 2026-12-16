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

Architecture
============

This page is the developer-facing map of ``rules_score``: how the Bazel
rules/macros are wired together, **which tool each rule invokes**, how the
tools interrelate, and what every tool does. It complements the
:doc:`rule reference <../reference/index>` and
:doc:`documentation guide <../user_guide/documentation>`. See
:doc:`build_flow` for staging and diagram tools.

Three layers
------------

``rules_score`` is organised in three layers. A user only touches layer 1; the
build wires layers 2 and 3 automatically.

#. **Macros / rules** (Starlark, ``private/*.bzl``) — the public work-product
   declarations (``feature_requirements``, ``architectural_design``, ``failure_modes``,
   ``safety_analysis``,
   ``unit``, ``component``, ``dependability_analysis``, ``dependable_element``,
   …). Each one declares actions and emits **providers**.
#. **Providers** (``providers.bzl``) — the typed contracts that carry data
   between rules (e.g. ``ArchitecturalDesignInfo``, ``AnalysisInfo``,
   ``FailureModesInfo``, ``FaultTreesInfo``,
   ``SphinxSourcesInfo``). The provider graph is the "API" between rules; see
   :doc:`../getting_started/general` for the rule map.
#. **Tools** — the executables each action runs. Some are vendored third-party
   tools (TRLC, Lobster, the PlantUML parser, Sphinx); some are local helpers
   under ``src/`` (``lobster_sphinx_needs.py``, ``safety_analysis_assembler.py``,
   ``unit_tests_page.py``, ``sphinx_html_merge.py``). The FMEA fault-tree processing lives in the Rust
   ``puml_cli`` (FTA mode, backed by the ``puml_fta`` crate).

Rule → provider map
-------------------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Rule
     - Providers emitted
   * - ``assumed_system_requirements``
     - ``AssumedSystemRequirementsInfo``
   * - ``feature_requirements``
     - ``FeatureRequirementsInfo``
   * - ``component_requirements``
     - ``ComponentRequirementsInfo``
   * - ``assumptions_of_use``
     - ``AssumptionsOfUseInfo``
   * - ``*_requirements_spn``
     - Same as the TRLC counterpart
   * - ``architectural_design``
     - ``ArchitecturalDesignInfo``
   * - ``unit_design``
     - ``UnitDesignInfo``
   * - ``unit``
     - ``UnitInfo``, ``CertifiedScope``
   * - ``test_specification``
     - ``TestSpecificationInfo``
   * - ``component``
     - ``ComponentInfo``, ``CertifiedScope``
   * - ``failure_modes``
     - ``FailureModesInfo``, ``TrlcProviderInfo``
   * - ``fault_trees``
     - ``FaultTreesInfo``, ``TrlcProviderInfo``
   * - ``safety_analysis``
     - ``AnalysisInfo``, ``SafetyAnalysisProviderInfo``
   * - ``dependability_analysis``
     - ``DependabilityAnalysisInfo``
   * - ``dependable_element``
     - ``DependableElementInfo``, ``CertifiedScope``,
       ``DependableElementLobsterInfo``, ``ForwardedAoUInfo``,
       ``SphinxIndexFileInfo``, ``SphinxDocsLibraryInfo``, ``SphinxModuleInfo``
       and ``SphinxNeedsInfo`` on ``<name>``

All documentation rules also emit ``SphinxSourcesInfo`` for the Sphinx assembly:
``entries``, the pages the parent lists in its toctree, and ``files``, filesets
that map each file of the subtree to its path in the documentation tree
(``private/docs_tree.bzl``). The ``dependable_element`` stages all subtrees and
fails if two files claim one path. ``unit`` and ``component`` render their own
pages; the ``dependable_element`` renders the section pages and the index.
``architectural_design``, ``unit_design`` and ``safety_analysis`` place
``x.puml.score.svg``, the diagram drawn without links (for an FTA: with the links the
assembler adds to a copy), beside each ``x.puml``;
``--output_groups=score_svg`` builds only those. ``DiagramRender`` failures are
fatal at ``release`` maturity; at ``development`` maturity PlantUML's error SVG
is embedded and a ``plantuml.syntax`` finding is written to the ``sarif`` output
group, including when the SVG action is served from cache.
``srcs``, ``deps`` and ``aux_srcs`` are deprecated and removed in 4.0.0. Until then
``aux_srcs`` holds the document files that have no toctree entry, and ``srcs`` the
other own files. The exported templates ``dependable_element_index``,
``section_page`` and ``puml_diagram`` (``templates/*.template.rst``) are no longer
used by the rules; they are kept and removed in 4.0.0, too.

Rule → tool invocation map
--------------------------

The figure below shows, for each rule, the tool(s) it drives during
``bazel build`` / ``bazel test``. Green boxes are local helpers shipped in this
repository; blue boxes are external tools.

.. uml:: ../_assets/tooling_chain.puml
   :align: center
   :alt: Which tool each rules_score rule invokes
   :width: 100%

Tool inventory
--------------

Every tool below is also registered as a ``ToolQualification.Tool`` record in
``trlc/config/tools.trlc`` so it can be referenced from use cases, potential
errors and tool requirements (see :doc:`../qualification/index`). Per-tool READMEs
are rendered under :doc:`../reference/tools/index`.

.. list-table::
   :header-rows: 1
   :widths: 16 22 22 40

   * - Tool
     - Binary / label
     - Invoked by
     - Function
   * - **Bazel**
     - build system
     - all rules
     - Orchestrates the action graph, propagates providers, enforces hermetic
       builds, and wires certified-scope, integrity-level and maturity checks
       into the ``dependable_element`` verdict test.
   * - **TRLC**
     - ``@trlc//tools/trlc_rst:trlc_rst`` + TRLC parser;
       ``@trlc//:trlc_binary``; ``trlc_check_runner`` for the verdicts of the
       requirements and the ``architectural_design`` public API records
     - ``feature_requirements``, ``component_requirements``,
       ``assumed_system_requirements``, ``failure_modes``, ``safety_analysis``
     - Parses and type-checks requirement / FMEA records against the ``.rsl``
       metamodel and renders them to ``.rst``.  ``trlc_rst`` also ships a
       reusable ``TRLCRST`` library that ``safety_analysis_assembler`` links directly to
       build the FMEA page from a single in-process parse (no per-record
       ``.inc`` files).
   * - **lobster_sphinx_needs**
     - ``src/lobster_sphinx_needs.py`` (local)
     - ``feature_requirements_spn``, ``component_requirements_spn``,
       ``assumed_system_requirements_spn``
     - Counterpart of ``lobster-trlc``: converts Sphinx-Needs ``needs.json``
       requirements, already validated by Sphinx-Needs, into the same LOBSTER
       requirement items.
   * - **parse_test_spec**
     - ``src/test_case_coverage/parse_test_spec.py`` (local)
     - ``test_specification`` rule
     - Validates a formal RST test specification (Test Goal, Test Focus, Test
       Steps) and writes it as normalized JSON for the test case coverage runners.
   * - **PlantUML Parser**
     - ``@score_tooling//plantuml/parser:parser`` (Rust)
     - ``architectural_design``, ``unit_design``
     - Parses ``.puml`` diagrams into a FlatBuffers AST (``.fbs.bin``, one
       ``root_type`` per diagram kind), emits ``public_api.trlc`` (one
       ``ApiMethod`` TRLC record per public method of the ``public_api`` class
       diagrams; see ``--api-output-file``).  Rejects syntactically invalid diagrams with a non-zero exit code.
   * - **diagram_render**
     - ``//bazel/rules/rules_score:diagram_render`` (Python, hermetic PlantUML and Graphviz)
     - ``architectural_design``, ``unit_design``, ``safety_analysis``
     - Draws each ``.puml`` to ``<diagram>.puml.score.svg`` without links (``DiagramRender``);
       ``clickable_plantuml`` embeds it in the Sphinx build. At ``release`` maturity, rejected
       diagrams fail the docs action; at ``development``, PlantUML's error SVG is embedded and
       the rejection is reported as a warning and in the ``sarif`` output group.
   * - **puml_cli (FTA mode)**
     - ``//plantuml/parser/puml_cli`` ``--fta-output-dir`` (Rust; FTA model in
       the ``puml_fta`` crate)
     - ``safety_analysis``
     - Analysis only: parses the ``$FailureMode`` / ``$RootCause`` / gate macro
       calls of each root-cause FTA diagram and emits ``fta_events.trlc``, a
       generated stub file (the ``fta_package`` of the ``safety_analysis``)
       containing one ``RootCause`` record per reachable ``$RootCause`` alias; each
       record lists the failure modes of the ``$FailureMode`` root it hangs
       under, and ``fault_trees.json``, which lists per diagram the failure modes,
       root causes and transfer gates it draws.  The authored
       diagram keeps its ``!include fta_metamodel.puml``; the metamodel ships in
       the docs toolchain runfiles and is put on PlantUML's global include path
       (``-Dplantuml.include.path``) so the include resolves at render even under
       sphinxcontrib-plantuml's ``-pipe`` mode.  Unrooted root causes and
       malformed TRLC aliases are reported as build warnings rather than silently
       dropped.
   * - **safety_analysis_assembler**
     - ``//bazel/rules/rules_score:safety_analysis_assembler``
       (``src/safety_analysis_assembler.py``, local; links the ``TRLCRST`` library)
     - ``safety_analysis``
     - Assembles the failure-mode-centric ``safety_analysis.rst`` from ``fta_events.trlc``
       plus the FailureMode / RootCauseAssessment / AoU / CompReq / AssumedSystemReq records in one
       in-process TRLC parse: an overview table, one section per failure mode
       (detail plus one card per root cause with the measures its assessment
       lists, or a "No assessment" flag), a section drawing every fault-tree
       diagram once, with its failure modes and with links from each drawn
       failure mode, root cause and transfer gate to its place on the page
       (``fault_trees.json`` says which elements a diagram draws), and a list of
       all measures.  Links between records
       are the typed TRLC references; coverage of them is checked by lobster.
   * - **unit_tests_page**
     - ``//bazel/rules/rules_score:unit_tests_page``
       (``src/unit_tests_page.py``, local)
     - ``unit``
     - Renders the *Tests* section of the unit page: one collapsed dropdown per
       test case (traced requirements, Given/When/Then, test specification),
       read from the unit's ``gtest.lobster`` with the reader of the test case
       coverage. Instances of a parameterized or typed test that verify the
       same share one dropdown with their count. The page shows what the
       tests verify, not whether they pass; that is the result of
       ``bazel test``. The requirement IDs are plain
       text, as a test case may trace to a requirement outside the
       documentation build.
   * - **Lobster**
     - ``@lobster//`` : ``lobster-trlc``, ``lobster-report``,
       ``lobster-ci-report``, ``lobster-html-report``, ``gtest_report``
     - ``*_requirements``, ``failure_modes``, ``safety_analysis``, ``unit``, ``dependability_analysis``,
       ``dependable_element``
     - The traceability backbone. ``lobster-trlc`` extracts ``.lobster`` items
       from TRLC; ``gtest_report`` turns test results into ``.lobster``;
       ``lobster-report`` aggregates against a generated config;
       ``lobster-ci-report`` is the **pass/fail gate** and
       ``lobster-html-report`` renders a standalone report.
   * - **lobster-rst-report**
     - ``//tools/lobster_rst_report:lobster-rst-report``
     - ``dependable_element``, ``lobster_report_rst``
     - Renders the traceability report for Sphinx. Shares GoogleTest instance
       grouping with ``unit_tests_page`` and preserves every item's anchor
       and coverage counts.
   * - **Architecture Verifier**
     - ``//validation/core:validation_cli``
     - ``dependable_element`` test target
     - Compares the *current* architecture (components/units collected from the
       implementation tree via an aspect, serialised to ``architecture.json``)
       against the *expected* architecture (static/dynamic ``.fbs.bin`` from
       ``architectural_design``). Fails the test on a mismatch. Also
       validates sequence refinement across the designs of the dependable
       element. A second run with ``--links-output --links-only`` writes
       ``diagram_links.json`` without validating, the cross-diagram links
       (element, call and ``arch-ref`` links) the ``clickable_plantuml`` Sphinx
       extension injects. See :ref:`diagram-links-data-flow`.
   * - **Dependable-element structural checks**
     - ``private/de_checks.bzl`` (Starlark)
     - ``dependable_element`` test target
     - Certified scope, integrity level and maturity checks. Analysis writes
       the findings to ``structural_findings.txt`` and the verdict test
       script reports them.
   * - **Sphinx (Docs)**
     - Sphinx build binary (``src/sphinx_wrapper.py``, resolved via the
       registered ``sphinx_toolchain``), HTML merge tool
       (``src/sphinx_html_merge.py``, a private rule detail — not toolchain-
       configurable), ``sphinx_module_ext``, ``trlc`` Sphinx extension
       (``@trlc``)
     - ``sphinx_module``, ``dependable_element``
     - Two-phase documentation build: **phase 1** (``<name>_needs`` target)
       runs Sphinx with ``--builder needs`` to emit ``needs.json`` containing
       any native ``sphinx-needs`` (``.. need::``) directives found in the
       sources.  **Phase 2** (``<name>`` target) runs Sphinx with
       ``--builder html``, resolving ``trlc`` ``.. requirement:definition::``
       cross-references within the relocated source tree and consuming
       ``needs.json`` files of all ``deps`` via ``needs_external_needs_json``
       for cross-module ``sphinx-needs`` links.
       ``src/sphinx_html_merge.py`` then merges dependency HTML directories
       into the final output site and indexes it with Pagefind
       (``pagefind-bin``) when the default ``score_theme`` is used (not with
       ``sphinx_rtd_theme``).
       See :ref:`two-phase-sphinx-build` for details.
   * - **Lobster Bazel**
     - ``//lobster_bazel:lobster_linker`` (``parse_source_files.py``)
     - ``rules_score_impl`` (tool-qualification chain)
     - Scans source files (C/C++, Rust, Python, Starlark, TRLC) for
       single-line tracing tags (``lobster-trace`` / ``req-traceability``) and
       emits a ``.lobster`` file. This is what closes the qualification chain
       from **Tool Requirements down to the implementing source code**.
   * - **Manual Analysis**
     - ``//manual_analysis`` (``manual_analysis`` macro)
     - standalone qualification activity
     - Captures human review verdicts against an analysis spec, locks them to a
       committed lock/results file, and emits the verdict as ``.lobster`` so
       manual judgements participate in the same traceability report as the
       automated checks.

.. note::

   ``tools.trlc`` also registers placeholder tools that are not yet wired into
   any action: ``PlantumlLinter``, ``PlantumlFormatter``, ``LibClang`` (planned
   C/C++ design extraction), ``BazelMetamodel`` (the FlatBuffers architecture
   schema, currently embedded in the parser/verifier), and ``AIChecker``. They
   exist so use cases and tool requirements can already reference them.

How the tools interrelate — the traceability data flow
------------------------------------------------------

The unifying idea is that **every artefact is reduced to a ``.lobster`` file**,
and all ``.lobster`` files are aggregated and gated by Lobster. Different tools
feed that pipeline:

.. uml:: ../_assets/traceability_dataflow.puml
   :align: center
   :alt: Traceability data flow from artefacts to the lobster gate
   :width: 100%

* **Requirements** (``.trlc``) → ``lobster-trlc`` → ``requirements.lobster``.
* **Public API diagrams** (``public_api.puml``) → PlantUML parser →
  ``public_api.trlc`` (``ApiMethod`` records) → ``lobster-trlc`` →
  ``<architectural_design>.lobster`` (enables failure-mode-to-interface tracing).
* **FMEA** (``failure_modes`` / ``assessments.trlc``) → ``lobster-trlc``;
  **FTA** (``fta_*.puml``) → ``puml_cli`` (FTA mode) → ``fta_events.trlc`` →
  ``lobster-trlc`` → ``<safety_analysis>.lobster``.
* **Unit tests** (gtest) → ``gtest_report`` → ``<unit>.lobster``.

.. _diagram-links-data-flow:

Diagram links data flow (sequence refinement)
---------------------------------------------

The same inputs feed two runs of the Architecture Verifier: validation
(findings in the ``dependable_element`` test output) and the links run (``diagram_links.json``).
Only refinements that pass the refinement check are linked, so a finding
removes the link. ``clickable_plantuml`` then puts the links into the SVG
``DiagramRender`` drew, or into the UML text of a diagram Sphinx draws (see
``plantuml/sphinx/clickable_plantuml/README.md``).

.. code-block:: text

    .puml --puml_cli--> *.fbs.bin --+
    architecture.json --------------+--> validation_cli --> test findings
                                    |
                                    +--> diagram_links.json
                                           --> clickable_plantuml --> linked diagram in HTML

**Inputs.** ``validation_cli --inputs`` takes a JSON bundle written by the ``dependable_element``
rule:

.. list-table::
   :header-rows: 1
   :widths: 25 75

   * - Key
     - Content
   * - ``architecture``
     - ``architecture.json``, the element tree (SEooC, component, unit).
   * - ``component_diagrams``
     - Static ``.fbs.bin`` of every ``architectural_design``.
   * - ``sequence_diagrams``
     - Dynamic ``.fbs.bin`` of every ``architectural_design``.
   * - ``link_diagrams``
     - Further diagrams that only take part in the links (public and internal API, unit design);
       set for the links run only.

A sequence ``.fbs.bin`` holds the diagram ``name`` (the ``@startuml`` name that ``arch-ref`` names),
its ``source`` path, the ``participants`` (uid, display name, ``<<external>>`` flag) and a tree of
nodes: interactions, lifecycle, ``alt``/``opt``, ``loop``, ``par``, ``break`` and ``ref over``
references. A reference holds its participants and its text (``arch-ref <name>`` or
``score-window-end``). Every node carries its source ``file`` and ``line``.

**Outputs.**

.. list-table::
   :header-rows: 1
   :widths: 25 75

   * - Artefact
     - Content
   * - Test findings
     - One failure per finding (``ZoomExit*``, ``SameLevelAsync*``, ``InteractionRef*``) with the
       sequence diagram, source file and line, and the enclosing groups as ``sequence context``.
   * - ``diagram_links.json``
     - ``version`` (1), ``element_links[]`` (``source``, ``alias``, ``target``), ``call_links[]``
       (``source``, ``line``, ``method``, ``targets[]``) and ``ref_links[]`` (``source``, ``line``,
       ``target``). ``ref_links`` is optional for readers; ``line`` is the 1-based line in ``source``.
   * - Linked diagram
     - The UML text of each diagram in the HTML build: ``url of`` directives, linked call labels,
       linked ``arch-ref`` texts. One-line ``score-window-end`` markers are removed.

The specification of the checks is ``validation/core/docs/specifications/sequence_refinement.md``.

Lobster report assembly (``dependable_element``)
-------------------------------------------------

The ``config → report.json → gate`` box in the diagram above is itself a
multi-step pipeline, all inside the ``dependable_element`` ``_index`` rule.
Stages A–D turn the collected ``.lobster`` inputs into the aggregated report;
stages E–G render it as Sphinx documentation and expose it to the pass/fail
test and to other rules.

.. uml:: ../_assets/lobster_report_assembly.puml
   :align: center
   :alt: How dependable_element assembles and publishes the lobster report
   :width: 100%

#. **Config** — the rule writes a LOBSTER YAML config with one
   ``lobster_level()`` per level that has sources (release mode force-emits
   empty verification levels so a missing one still fails the gate).
#. **Report** — ``lobster-report`` aggregates all levels/inputs against that
   config into ``report.json``, the single artefact everything below reads.
#. **HTML** — optional standalone convenience artefact.
#. **Multi-page RST** — ``lobster-rst-report --out-dir`` renders one page per
   level plus an ``index.rst`` into a directory artefact.
#. **Index** — ``render_index`` writes the ``index.rst`` of the element with a
   ``Traceability`` entry pointing at that directory, but only if it was
   actually produced.
#. **Publish** — ``report.json`` (plus HTML/RST) are exposed via
   ``DependableElementLobsterInfo`` on ``<name>_index``, so the ``<name>`` test
   can gate on it (``lobster-ci-report``) and the ``<name>_doc``
   ``sphinx_module`` can render it into the final HTML.

Validation and coverage propagation
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

- ``ArchitecturalDesignInfo.validation_logs``: deprecated and always empty;
  removed in 4.0.0.
- ``ComponentTestCaseCoverageInfo``: a component that sets
  ``test_case_coverage_lock`` runs its coverage-lock build action, which
  never fails; the component verdict test reports the findings file. The
  provider carries the resulting ``.lobster`` files of the component and its
  nested components to the dependable element.
- Validation, safety and traceability findings are reported by
  ``bazel test //pkg:<dependable_element>``. The facade's ``DefaultInfo`` only
  contains the verdict executable; rules select the ``rules_score_docs``,
  ``rules_score_rst`` or ``score_index`` output group to consume those outputs, and
  users build ``<name>_doc`` for the HTML site. The legacy
  ``debug`` output group remains deprecated, empty and scheduled for removal
  in 4.0.0.

.. _two-phase-sphinx-build:

Two-phase Sphinx build
----------------------

Every ``sphinx_module`` call expands into **two** Bazel targets that run
sequentially:

.. code-block:: text

   <name>_needs  (phase 1 — needs builder)
   <name>        (phase 2 — HTML builder)

Phase 1 — ``<name>_needs``
~~~~~~~~~~~~~~~~~~~~~~~~~~

Sphinx is invoked with ``--builder needs`` against the **static docs/ source
tree** (only ``srcs`` files — the checked-in ``.rst``/``.md`` files plus the
generated ``trlc_rst`` outputs that are listed as label targets in ``srcs``).
Generated/external files from ``renamed_srcs`` and ``docs_library_deps`` are
**not** included; their toctree entries produce ``toc.not_readable`` warnings
that are suppressed in ``conf.template.py`` (see below for why this is safe).

The needs builder scans every document for ``.. need::`` directives
(``sphinx-needs`` native format) and writes them to a ``needs.json`` file.

The ``toc.not_readable`` suppression in ``conf.template.py`` is safe for the
HTML phase because that phase relocates every file into a staging directory, so
it never encounters an unresolvable toctree entry.

The resulting ``needs.json`` (empty for modules whose requirements are authored
in TRLC rather than native ``sphinx-needs`` format) is wrapped in a
``SphinxNeedsInfo`` provider and propagated transitively so that every
downstream module can consume it.

Phase 2 — ``<name>``
~~~~~~~~~~~~~~~~~~~~

Sphinx is invoked with ``--builder html`` against a **relocated copy** of all
source files (``srcs``, ``renamed_srcs``, ``docs_library_deps``) symlinked into
a unified staging directory under ``bazel-bin/``.

This is also where ``.. requirement:definition::`` directives (from the ``trlc``
Sphinx extension) are processed and cross-references resolved.  The raw
requirement records come from ``.trlc`` source files compiled by the
``trlc_rst`` Bazel rule into ``.rst`` files that contain the directives.  The
chain is:

.. code-block:: text

   *.trlc
     └─ trlc_rst  (Bazel rule, @trlc)
          └─ requirements_rst.rst  (.. requirement:definition:: <ID> ...)
               └─ Sphinx HTML builder  (resolves {requirement:downstream-ref})

Before the HTML build starts, ``sphinx_module_ext.py`` reads the aggregated
``needs_external_needs.json``
(written by the Bazel rule from all incoming ``SphinxNeedsInfo`` providers) and
populates the ``needs_external_needs`` Sphinx configuration key. This tells
``sphinx-needs`` where to find the ``needs.json`` of each dependency and what
base URL to use for generated hyperlinks, so a ``{requirement:downstream-ref}``
role in a spec file can link directly to the requirement definition page in the
dependency's HTML.

After the HTML build, ``src/sphinx_html_merge.py`` copies each dependency's
output directory into ``<name>/html/<repo>/<package>/<dep-name>/`` (the
dependency's label path, see :doc:`../reference/outputs`) so
the final site is self-contained and same-named dependencies from different
packages or repositories stay apart. Sites built with ``score_theme`` are then
indexed with Pagefind into ``<name>/html/_pagefind/``; Sphinx writes no
``searchindex.js``.

.. code-block:: text

   deps[*].needs.json  ──► needs_external_needs.json
                                  │
   sources (all relocated) ───────┤
                                  ▼
                           Sphinx HTML builder
                                  │
                           <name>/_html/  ──► sphinx_html_merge
                                                     │
                                              <name>/html/
                                              ├── index.html
                                              ├── _pagefind/           ← search index
                                              ├── <repo>/<pkg>/dep1/   ← merged
                                              └── <repo>/<pkg>/dep2/   ← merged

.. _safety-analysis-doc-pipeline:

Safety analysis document pipeline
----------------------------------

The component diagram below shows how the FMEA **input artifacts** — authored
``.trlc`` records and ``fta_*.puml`` diagrams plus the tooling defaults
(``ScoreReq`` ``.rsl`` spec, ``fta_metamodel.puml``, ``safety_analysis.template.rst`` and
the lobster configs) — flow through the in-process tool actions of the
``safety_analysis`` rule (with the ``failure_modes`` target as input) into the generated files, the providers, and finally the Sphinx
staging tree.  Blue boxes are authored sources, light-blue are tooling defaults,
green components are the tool actions, orange boxes are generated files, yellow
boxes are the provider payloads, and the purple box is the staging directory
consumed by Sphinx.

.. uml:: ../_assets/safety_analysis_doc_pipeline.puml
   :align: center
   :alt: Safety analysis document pipeline
   :width: 100%

``failure_modes`` holds the ``FailureMode`` records. ``safety_analysis`` consumes
the failure modes, the fault-tree diagrams (``srcs``, ``fta_package``), the
assessments (``assessments``) and the measures they list (``safety_measures``).
The deprecated ``fault_trees`` rule (removal in 4.0.0) is the old stand-alone
producer of the root causes and is consumed via
``safety_analysis(fault_trees = ...)``.

``failure_modes`` runs ``lobster-trlc`` over its records into
``<name>.lobster``; it provides ``FailureModesInfo`` and ``TrlcProviderInfo``.

The ``safety_analysis`` rule drives these actions and is a **test rule**:

#. **puml_cli (FTA mode)** parses each ``fta_*.puml`` directly (no rewriting)
   and writes ``fta_events.trlc`` (the generated ``RootCause`` stubs) and
   ``fault_trees.json`` (what each diagram draws); diagram
   defects only warn here. The
   diagrams keep their ``!include fta_metamodel.puml``; the metamodel is on
   PlantUML's global include path (shipped in the docs toolchain runfiles), so
   it resolves at render time.
#. **safety_analysis_assembler** consumes ``fta_events.trlc`` and ``fault_trees.json``, and parses the
   FailureMode / RootCauseAssessment / AoU / CompReq ``.trlc`` records (with
   the ``.rsl`` spec for import resolution) in a single in-process ``TRLCRST``
   pass, expanding ``safety_analysis.template.rst`` into
   ``safety_analysis.rst``. It only renders; it does not judge consistency.
#. **lobster-trlc** turns the root causes into ``fta_root_causes.lobster`` and
   the RootCauseAssessment records into ``assessments.lobster``; AoU,
   ``CompReq`` and ``AssumedSystemReq`` measures are traced at their own level.
#. **lobster report** of the analysis itself: public API ← failure modes ← root
   causes ← assessments. Its assessment items (``sa_assessments.lobster``) trace
   only to root causes, so the report needs no measures. The public API comes
   from ``FailureModesInfo.public_api_lobster_files``.

``bazel test`` of the ``safety_analysis`` runs, in order:

#. ``puml_cli --fta-check`` on the diagrams (strict: duplicate aliases,
   dangling root causes and transfer gates, reported together; nothing is
   written). The diagrams are the ``srcs`` or those of the deprecated
   ``fault_trees`` target.
#. The ``safety_analysis_check`` TRLC plugin
   (``trlc_check_runner --check trlc_checks.safety_analysis_check`` with
   ``--check-config``, the scope file of the safety analysis: its failure modes,
   assessments, measures and fault-tree events).
#. ``lobster-ci-report`` on the report of the analysis.

``maturity`` governs all three. The ``dependable_element`` report holds the
full chain: public API ← failure modes ← root causes ← assessments, which trace
to the root causes and to the
own AoUs (union over its ``dependability_analysis`` targets); the AoU-assessed
check and the measure version pins are lobster's there. The
``dependability_analysis`` builds no report. A ``dependable_element``
with a public API requires a ``dependability_analysis`` with ``arch_design`` to
cover it.

A ``component`` is a test rule as well. Its report covers the component and its
nested components; their unit test items are merged with
``merge_lobster_items --kind activity``.

``SphinxSourcesInfo`` of ``safety_analysis`` holds ``safety_analysis.rst``, its
only toctree entry, and beside it the authored ``fta_*.puml`` diagrams that the
page embeds with ``.. uml:: <name>``; ``clickable_plantuml`` swaps in the SVG drawn from the
linked copy that ``safety_analysis_assembler`` writes (``--linked-diagrams-dir``). The metamodel resolves via PlantUML's global
include path.

``SafetyAnalysisInfo`` carries the typed lobster files (failure modes, root
causes, assessments), the TRLC files, the check scope file and the AoU targets
for the ``dependability_analysis``. (``AnalysisInfo`` and
``SafetyAnalysisProviderInfo`` remain for compatibility.) The AoU targets passed
as ``safety_measures`` are the source the
``dependable_element`` derives its own AoUs from (deduplicated by label); it
forwards them to dependees and merges them with the received AoUs.
``merge_lobster_items`` collapses an item defined by several lobster files
(the same AoU or measure reached via several safety analyses, dependability
analyses or dependencies): identical definitions collapse, conflicting
definitions fail the build.
``lobster_relocate`` rewrites the location of the lobster items of generated
TRLC (root causes, public API methods) from the generated file to the
``<diagram>:<line>`` held in the ``diagram`` and ``line`` fields of each record.

.. _hermetic-tool-path-resolution:

Hermetic tool path resolution
------------------------------

Background: Bazel action environment
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

Paths available at **analysis time** (Starlark ``ctx.executable.foo.path``,
``ctx.executable.foo.short_path``) are always relative to the *execroot* —
the per-action working directory Bazel creates under the output base.  Two
variants exist:

- ``file.path`` — ``bazel-out/<config-hash>/bin/third_party/docs_runtime/dot``.
  Contains the exec-configuration hash; valid only at action run-time as a
  path relative to ``cwd``.
- ``file.short_path`` — ``third_party/docs_runtime/dot`` (or
  ``../external_repo/…``).  Hash-free; stable across rebuilds; the canonical
  **rlocation key** after stripping a leading ``../``.

What the rule passes
~~~~~~~~~~~~~~~~~~~~~

For each tool ``sphinx_module.bzl`` computes both variants and injects them as
environment variables:

.. code-block:: text

   PLANTUML_BIN      = ctx.executable._plantuml.path      (execroot-relative)
   PLANTUML_BIN_RLOC = ctx.executable._plantuml.short_path (rlocation key)
   GRAPHVIZ_DOT      = ctx.executable._graphviz.path      (execroot-relative)
   GRAPHVIZ_DOT_RLOC = ctx.executable._graphviz.short_path (rlocation key)
   FTA_METAMODEL_DIR = ctx.files._fta_metamodel[0].dirname (execroot-relative)
   PLANTUML_FONTCONFIG_DIR = ctx.files._plantuml_fontconfig[0].dirname (execroot-relative)

``FTA_METAMODEL_DIR`` and ``PLANTUML_FONTCONFIG_DIR`` only need the
execroot-relative directory (no ``*_RLOC`` variant); they aren't executables
so there's no runfiles-manifest entry to key a lookup on, and Python resolves
their contents by simple ``os.path.join`` once the directory itself has been
made absolute (see below).

``PLANTUML_FONTCONFIG_DIR`` points at
``//third_party/plantuml:fontconfig_fallback``: a ``fontconfig.properties.tpl``
template plus a bundled ``LiberationSans-Regular.ttf`` font.
``sphinx_conf_helpers.resolve_plantuml_fontconfig()`` substitutes the font's
absolute path into the template, writes the result to a temp file, and
``resolve_plantuml_command()`` passes it to PlantUML via
``--jvm_flag=-Dsun.awt.fontconfig=<path>``. This makes
``sun.awt.X11FontManager`` use the bundled font directly instead of querying
the native libfontconfig library / host-installed fonts, which otherwise
makes PlantUML crash with ``Fontconfig head is null, check your fonts or
fonts configuration`` in minimal containers/toolchains that have neither.

The rlocation keys (``*_RLOC``) are computed once at analysis time:

.. code-block:: python

   _gv_short = ctx.executable._graphviz.short_path
   _graphviz_rloc = (
       _gv_short[3:]                                    # strip "../"
       if _gv_short.startswith("../")
       else ctx.workspace_name + "/" + _gv_short
   )

This matches the Bazel runfiles convention used internally by the
``exec_in_sysroot`` wrapper itself (``rlocation
'<workspace>/third_party/docs_runtime/dot'``).

How conf.template.py resolves the paths
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

``conf.py`` is loaded during **Sphinx initialisation**, before Sphinx performs
any ``os.chdir()``.  Bazel guarantees that the action's ``cwd`` equals the
execroot at process start.  Therefore a single ``os.path.abspath()`` call
converts the execroot-relative ``*_BIN`` / ``*_DOT`` value to a stable
absolute path for the entire action lifetime:

.. code-block:: python

   plantuml_path = os.path.abspath(os.environ["PLANTUML_BIN"])
   graphviz_dot  = os.path.abspath(os.environ["GRAPHVIZ_DOT"])


Why rlocation alone cannot resolve the binary
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

A natural question is: why not call
``python.runfiles.Runfiles.Create().Rlocation(graphviz_rloc_key)`` directly and
skip the ``abspath`` step?

Two reasons make this impractical:

1. **Wrong ``RUNFILES_DIR``.**  The Sphinx Python process inherits
   ``RUNFILES_DIR`` pointing to the *sphinx tool's* own runfiles tree (set by
   the ``rules_python`` ``py_binary`` launcher).  The Graphviz and PlantUML
   tools are in ``tools=`` of the action, which makes their files available in
   the sandbox but does **not** merge them into the sphinx binary's runfiles.
   Calling ``Runfiles.Create()`` without an override therefore searches the
   wrong tree and returns ``None`` for both tool keys.

2. **The symlink-path problem.**  As a workaround one could construct
   ``Runfiles.Create({"RUNFILES_DIR": abspath_dot + ".runfiles"})`` (the
   companion runfiles directory Bazel creates for every executable).  The dot
   wrapper *is* a member of its own runfiles tree (``exec_in_sysroot`` adds
   the generated script to ``ctx.runfiles(files=[out, …])`` so the smoke test
   can resolve it via ``rlocation``).  However, ``Runfiles.Rlocation()``
   returns the path **inside the symlink forest**, not the real binary path.
   Passing that symlink path to a subprocess means ``$0`` is the symlink, so
   ``$0.runfiles/`` does not exist and the wrapper's runfiles bootstrap falls
   back to ``RUNFILES_DIR`` — which still points to the sphinx binary's
   runfiles.  The wrapper fails to find ``SYSROOT_DIR`` and ``FAKECHROOT_WRAPPER``
   and exits with an error.

The ``os.path.abspath()`` approach avoids both issues: it yields the real
binary path (not a symlink in a runfiles forest), so ``$0.runfiles/``
bootstrapping in the wrapper works correctly.

The exec_in_sysroot wrapper's own runfiles bootstrap
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

The generated wrapper produced by ``exec_in_sysroot`` is a POSIX-``sh`` script
that contains an inline runfiles initialisation block (no ``bash`` and no
``runfiles.bash`` dependency):

.. code-block:: sh

   if [ ! -d "${RUNFILES_DIR:-/dev/null}" ] && \
      [ ! -f "${RUNFILES_MANIFEST_FILE:-/dev/null}" ]; then
     if [ -f "$0.runfiles_manifest" ]; then
       RUNFILES_MANIFEST_FILE="$0.runfiles_manifest"; export RUNFILES_MANIFEST_FILE
     elif [ -f "$0.runfiles/MANIFEST" ]; then
       RUNFILES_MANIFEST_FILE="$0.runfiles/MANIFEST"; export RUNFILES_MANIFEST_FILE
     elif [ -d "$0.runfiles" ]; then
       RUNFILES_DIR="$0.runfiles"; export RUNFILES_DIR
     fi
   fi

Because ``graphviz_dot`` is the **absolute** path to the real binary (not a
symlink), ``$0`` equals that absolute path, and ``$0.runfiles/`` is the actual
companion runfiles directory Bazel created for the binary.  The block resolves
``RUNFILES_DIR`` (or ``RUNFILES_MANIFEST_FILE``) from ``$0.runfiles/``, and a
small inline ``rlocation`` helper then looks up ``SYSROOT_DIR`` and the
fakechroot wrapper — regardless of what ``RUNFILES_DIR`` the parent process
(Sphinx/Python) has set in its environment.

PlantUML and the hermetic dot
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

``sphinxcontrib.plantuml`` invokes PlantUML via
``shlex.split(app.config.plantuml)``.  The ``plantuml`` config value always
points at the hermetic dot (there is no fallback):

.. code-block:: text

   <abs_plantuml_path> -graphvizdot <abs_graphviz_dot>

This tells PlantUML to use the hermetic dot for its internal layout calls
(PlantUML generates a ``.dot`` intermediate for class/component/sequence
diagrams and hands it to graphviz for layout).
