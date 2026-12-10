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

Test Strategy
=============

Developer-facing description of how ``rules_score`` is tested. Tests are
layered; every behaviour is asserted at the lowest level that can observe it.

Levels
------

.. list-table::
   :header-rows: 1
   :widths: 12 30 14 22 22

   * - Level
     - Location
     - Module
     - Framework
     - Run
   * - TL0 tool unit
     - ``bazel/rules/rules_score/src/tests/``, ``bazel/rules/rules_score/src/test_case_coverage/``, ``plantuml/parser/``
     - root
     - ``py_test`` (pytest), ``rust_test``
     - ``bazel test //bazel/rules/rules_score/src/... //plantuml/parser/...``
   * - TL1 Starlark logic
     - ``bazel/rules/rules_score/private/tests/``
     - root
     - skylib ``unittest`` / ``loadingtest``
     - ``bazel test //bazel/rules/rules_score/private/tests/...``
   * - TL2 analysis contract
     - ``bazel/rules/rules_score/test/analysis/<rule>/``
     - ``test/``
     - skylib ``analysistest`` (existing), ``rules_testing`` (new)
     - ``cd bazel/rules/rules_score/test && bazel test //analysis/...``
   * - TL3 artifacts
     - ``bazel/rules/rules_score/test/artifacts/<rule>/``
     - ``test/``
     - golden files (``write_source_files``), assertions on action outputs
     - ``cd bazel/rules/rules_score/test && bazel test //artifacts/...``
   * - TL4 end-to-end
     - ``bazel/rules/rules_score/integration_test/``
     - own module
     - ``rules_bazel_integration_test`` (nested Bazel)
     - ``cd bazel/rules/rules_score/integration_test && bazel test //...``

``test/`` and ``integration_test/`` are separate Bazel modules (ignored by the
root workspace, consuming ``score_tooling`` via ``local_path_override``), so they
are run from their own directory and have their own CI jobs. TL1 runs in the root
CI step ``//bazel/rules/rules_score/... -//bazel/rules/rules_score/examples/...``;
the TL0 tools run there (``src/``) and in the ``//plantuml/...`` step (parsers).
All TL2 analysis tests live in ``analysis/<rule>/``. TL3 checks live in
``artifacts/<rule>/``: rendered sites in
``{dependable_element,unit,architectural_design,sphinx_module}``, safety-analysis
reports in ``safety_analysis/``, TRLC multi-spec checks in ``requirements/``,
and manual-analysis report checks in ``manual_analysis/``. The legacy
``test/BUILD`` keeps shared fixtures and the Bazel-version check. Shared
buildable TL3 fixtures live in ``lib/tl3``.
``analysis/dependable_element`` is the template for
new TL2 tests, ``analysis/requirements_spn`` and ``artifacts/requirements_spn``
show the single-action case, ``artifacts/component`` is the template for new
TL3 tests, the TL1 tests below are the template for new TL1 tests.

TL4 covers the two consumer use cases: ``seooc`` (a SEooC validated by
rules_score that consumes ``some_other_library``) and ``integrator``
(composition of SEooCs from other modules, including the alternate library
variant). TL4 does not run tests of dependency modules. CI runs
``some_other_library`` and ``minimal`` (the tutorial source) as standalone
module-root checks.

TL2 conventions
---------------

* One ``<rule>_test.bzl`` per rule in ``test/analysis/<rule>/``, exposing a
  ``<rule>_test_suite(name)`` macro that is instantiated in that directory's
  ``BUILD`` (``rules_testing`` ``analysis_test`` + ``test_suite``). Each test is
  a ``_<case>_test(name)`` function creating its fixtures and an
  ``_<case>_impl(env, target)`` function with the assertions.
* Shared helpers live in ``test/lib/``: ``analysis.bzl`` (``find_action``,
  ``argv_of``, ``flag_value``, ``file_write_json``, ``output_path``,
  ``template_substitutions``,
  ``expect_maturity_flags``, ``expect_failure_message``) and ``fixtures.bzl``
  (minimal ``manual`` fixtures such as ``fixture_dependable_element``, built
  with ``util.helper_target``). Derive fixture labels from the subject's label,
  not from literal names.
* The subject is the target that owns the actions, for example
  ``<name>_index`` of a ``dependable_element``. Pick actions by mnemonic and
  output name, not by position, and assert flags by presence or absence
  (``flag_value`` for flag/value pairs).
* Positive cases check providers, action arguments and ``FileWrite`` content.
  Negative cases use ``expect_failure = True`` for ``fail()`` paths reachable at
  analysis time; a ``development`` fixture asserts that the same input does not
  fail (the warning itself is not observable). Execution-time failures
  (validation CLI, lobster, coverage lock check) are not observable here; they
  belong to TL0 and TL4.
* Fixtures may violate release gates if the tested contract is analysis-only.
  This is allowed because they are ``manual`` helper targets that are never
  built.
* ``--analysis_testing_deps_limit`` only applies to tests that use a
  configuration transition (``config_settings``) and counts the direct edges of
  the test rule (4 for a ``dependable_element`` subject), so the default limit
  is no obstacle.

TL3 conventions
---------------

* One package per rule in ``test/artifacts/<rule>/``. Its ``BUILD`` builds a
  real chain (requirements → rule) and checks the output with a golden or a
  focused artifact assertion. ``component`` and ``dependable_element``
  fixtures are test rules: tag them ``manual`` so ``bazel test //...`` only runs
  the golden and output checks. They stay ``maturity = "development"``; checks of
  their verdict output replace the release gate, which the maturity fixtures in
  ``test/BUILD`` and TL4 cover.
* Inputs that only exist as analysis-time actions (``FileWrite``, symlinks,
  ``expand_template``) are asserted at TL2, not read back from a build.
  Reuse the buildable fixtures in ``//lib/tl3`` instead of root ``//:`` targets.
* Helpers live in ``test/lib/artifacts.bzl``: ``golden_test`` (wraps
  ``write_source_files``; its ``<name>`` target refreshes the golden, it is not
  a test itself), ``output_file`` (exposes the one file whose path ends in
  ``suffix`` from ``DefaultInfo`` or an output group) and
  ``component_architecture_lobster`` (reads ``ComponentInfo.architecture``).
  They are ``testonly``; no output group is added to the shipped rules for
  tests.
* Name goldens ``<output>.golden``. The suffix keeps formatters and the header
  check off generated content.
* ``bazel run //artifacts/<rule>:<name>`` refreshes a golden,
  ``//artifacts/<rule>:<name>_test`` diffs it. Review the golden diff like code.
* Verdict output of a ``development`` fixture is checked by ``verdict_output_test``
  (``lib/artifacts.bzl``), which runs the verdict executable; it is not a golden.

TL1 conventions
---------------

* One ``<module>_test.bzl`` per tested ``private/<module>.bzl`` in
  ``private/tests/``, exposing a ``<module>_test_suite(name)`` macro that is
  instantiated in ``private/tests/BUILD``. The ``l1`` test suite aggregates all.
* Tests use skylib ``loadingtest``: one test target per ``loadingtest.equals``
  case, named ``<suite>_<case>``. Only functions that need no real ``ctx`` or
  action belong here; fake files and contexts with ``struct(...)``.
* ``@score_tooling`` is the main repository in the root module. For
  external-repository cases use a dependency label such as ``@bazel_skylib//lib:...``
  and assert that its ``workspace_name`` is not empty.
* ``fail()`` paths and anything observing providers or actions are tested at TL2.

TL0 Python conventions
----------------------

* One ``<tool>_test.py`` per tool in ``src/tests/``, declared with the
  ``pytest_test`` macro (``src/tests/pytest_test.bzl``), which runs pytest on
  the file, writes the JUnit XML and maps ``--test_filter`` to ``-k``. Tests are
  plain ``unittest.TestCase`` classes run by pytest; there is no
  ``unittest.main()``. The ``tests`` test suite aggregates all.
* Data files are passed as ``$(rlocationpath ...)`` env vars and resolved with
  ``python.runfiles``, not relative paths.
* ``src/tests/`` is a separate package so that the non-recursive ``src/*.py``
  globs (``:py_srcs``, traceability) stay unchanged.
* Lint gate: ruff and ty must be clean for ``src/tests/...``::

    bazel build --config=lint --@aspect_rules_lint//lint:fail_on_violation \
        //bazel/rules/rules_score/src/tests/...

  The "Lint" workflow runs this as a blocking step; the tools in ``src/``
  are not yet covered by the gate.

Level responsibilities
----------------------

.. list-table::
   :header-rows: 1
   :widths: 14 26 30 30

   * - Level
     - Observes
     - Asserts
     - Does not assert
   * - TL0
     - Tool process with hand-written inputs
     - Parser/checker logic, exit codes, messages on broken input
     - Rule wiring
   * - TL1
     - Pure ``.bzl`` functions
     - Label keys, scope calculation, config building, view layout, provenance
     - Providers, actions
   * - TL2
     - Providers, actions, ``FileWrite`` content, analysis errors
     - Action arguments (maturity flags), ``validation_inputs.json`` and
       ``architecture.json`` content, ``expect_failure`` messages
     - Anything an action produces at execution time
   * - TL3
     - Real action outputs of one in-process build
     - Goldens for contract outputs, targeted assertions for the rest
     - User workflows, bzlmod consumption
   * - TL4
     - A consumer's ``bazel build`` / ``bazel test``
     - Outcome (pass/fail) and stderr pattern per case, ``.update`` workflows,
       bzlmod resolution with local overrides, toolchain/extension consumption
     - Output content (covered by TL3)

Example, "release gate fails the build": TL0 checks that the tool exits non-zero
on broken input, TL2 checks that no ``--warn-on-errors`` is passed under
``maturity = "release"``, TL4 checks that one broken fixture fails with the
expected message. Each level covers a different link of the chain.

TL4 conventions
---------------

``integration_test/`` runs each consumer in a copied child workspace and
starts a nested Bazel process. The runner overrides ``score_tooling`` and any
sibling modules with their source checkouts. It fails early when a consumer's
``local_path_override`` is missing from ``tl4_test(overrides = ...)`` or points
to a different checkout than the override. It does not modify example
workspaces or require a checked-in module lockfile. The outer Bazel test
inherits proxy variables, optional ``TL4_CACHE_DIR``, optional
``TL4_REPOSITORY_CACHE`` and optional ``TL4_DOWNLOADER_CONFIG``. When
``TL4_CACHE_DIR`` is set, Bazel uses ``$TL4_CACHE_DIR/repo`` and
``$TL4_CACHE_DIR/disk``, and Bazelisk uses ``$TL4_CACHE_DIR/bazelisk``; these
caches persist across test runs. ``TL4_REPOSITORY_CACHE`` replaces the
``repo`` directory, so CI reuses the repository cache that the nightly run
fills for the outer build. Each nested
Bazel has a separate output base, independent of the outer Bazel's user config.
``TL4_DOWNLOADER_CONFIG`` is the CI download mirror, passed as
``--downloader_config`` because ``user.bazelrc`` is not copied. CI restores the
disk cache saved by the nightly run on ``main``, never saves it from pull
requests, and sets the mirror and the shared repository cache.

Nested Bazel processes are independent and share only the content-addressed
caches, so TL4 tests run in parallel. Test results are never cached by Bazel
(``external``): the runner reads the consumer sources outside the declared
inputs. ``integration_test/.bazelrc`` limits concurrency with
``--local_test_jobs``, because each nested Bazel needs about 5 GB. CI streams
TL4 output, caps the job at 45 minutes, and uploads Bazel test logs on failure.

Example-mode tests first run ``bazel mod deps --check_direct_dependencies=error``,
so a dependency that score_tooling raises above the consumer's pin fails. They
report ``TL4 STAGE`` boundaries for each stage with
their duration. Case-mode tests validate the case file, then report each
``TL4 CASE`` command and its verdict. A failure skips later lines with the same
case ID but does not stop other cases. The final summary names each failed case
and command. Nested Bazel output is streamed, so
``bazel test //:<target> --test_output=streamed`` follows one nested test live.

``failure_cases/cases.tsv`` is tab-separated, with one command per row and five
non-empty fields. It includes both failure scenarios and the coverage-lock
update workflow::

   case_id<TAB>build|test|run<TAB>[flags ]target<TAB>pass|fail<TAB>ERE-or--

Lines for a case stay together and run in order. The target field may start with
space-separated flags (``--test_env=...``). ``test`` adds
``--test_output=errors``; ``-`` skips the output-pattern check and is not
allowed for ``fail`` rows. A ``pass`` row with a pattern expects a warning and
bypasses caches (``--noremote_accept_cached``; for ``test``,
``--test_output=all --nocache_test_results``). Add one isolated fixture package
for each failure and assert its stage and stable diagnostic pattern. Each gate
case ``<case>`` has a twin ``<case>_dev`` with ``maturity = "development"`` and
the same input: release fails, development passes and reports the same
finding. Keep positive, negative, and workflow fixtures out of ``examples/``.

Golden policy
-------------

Diff tests are used only at TL3 and only for structured, execution-time contract
outputs (for example ``*_architecture.lobster``). They are not used for
pass/fail logs, HTML, or content already readable at TL2
(``validation_inputs.json``, ``architecture.json``). Goldens are declared with
``write_source_files`` (``aspect_bazel_lib``): ``bazel run`` of the ``<name>``
target refreshes the golden, ``<name>_test`` diffs it. The ``.golden`` suffix
keeps formatters and header checks off generated content.

Fixture policy
--------------

* TL4 and ``examples/`` positive fixtures use ``maturity = "release"``: any
  finding fails their verdict, so previously hidden errors surface. TL3
  fixtures are the exception (see TL3 conventions).
* Negative fixtures use ``maturity = "development"`` (findings stay warnings)
  or are TL4 expected-failure cases.
* Examples under ``examples/`` are positive end-to-end fixtures. Negative and
  workflow fixtures live only in ``integration_test/``, never in examples.

Dependencies
------------

* ``test/``: ``rules_testing`` (new analysis tests) next to skylib (existing
  tests), ``aspect_bazel_lib`` (golden update targets). A ``diff_test`` keeps the
  module's own ``.bazelversion`` in sync with the root one.
* ``integration_test/``: ``rules_bazel_integration_test``. The nested Bazel
  version is read from the root ``.bazelversion``; a ``diff_test`` keeps the
  module's own ``.bazelversion`` in sync.
