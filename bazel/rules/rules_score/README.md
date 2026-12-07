<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Rules Score

Starlark rules implementing the **S-CORE** functional-safety development process
for safety related automotive software.

## Rules Overview

![Rules integration overview](docs/rules_score_overview.svg)

| Rule | Providers emitted |
|------|-------------------|
| `feature_requirements` | `FeatureRequirementsInfo` |
| `component_requirements` | `ComponentRequirementsInfo` |
| `assumptions_of_use` | `AssumptionsOfUseInfo` |
| `*_requirements_spn` | same as the TRLC counterpart |
| `architectural_design` | `ArchitecturalDesignInfo` |
| `unit` | `UnitInfo`, `CertifiedScope` |
| `test_specification` | `TestSpecificationInfo` |
| `component` | `ComponentInfo` |
| `failure_modes` | `FailureModesInfo`, `TrlcProviderInfo` |
| `fault_trees` | `FaultTreesInfo`, `TrlcProviderInfo` |
| `safety_analysis` | `AnalysisInfo`, `SafetyAnalysisProviderInfo` |
| `glossary` | `SphinxSourcesInfo` |
| `dependability_analysis` | `DependabilityAnalysisInfo` |
| `dependable_element` | HTML documentation zip (Sphinx) |

All rules also emit `SphinxSourcesInfo` for the documentation assembly pipeline.

---

## `feature_requirements` / `component_requirements`

```starlark
load("@trlc//:trlc.bzl", "trlc_requirements")
load("//bazel/rules/rules_score:rules_score.bzl", "feature_requirements")

trlc_requirements(
    name = "my_trlc_reqs",
    srcs = ["requirements.trlc"],
    spec = ["@score_tooling//bazel/rules/rules_score/trlc/config:score_requirements_model"],
)

feature_requirements(
    name = "my_feat_reqs",
    srcs = [":my_trlc_reqs"],
)
```

**`bazel build`** — collects `TrlcProviderInfo` from the underlying
`trlc_requirements` targets and produces `.lobster` files for LOBSTER.
Also generates a `_test` target that validates metamodel compliance.

---

## `assumptions_of_use`

```starlark
assumptions_of_use(
    name = "my_aou",
    srcs = ["assumptions.trlc"],
)
```

**`bazel build`** — renders the AoU TRLC sources and exposes their
LOBSTER traceability file via `AssumptionsOfUseInfo.aou_lobster`. An `AoU` does
not reference a root cause; a `RootCauseAssessment` of the `safety_analysis`
lists it as a measure.
Tracing to feature/assumed-system requirements is established at the
`dependable_element` level (via its own `requirements` attribute), not here.

---

## Requirements from Sphinx-Needs (`*_spn`)

```starlark
load(
    "//bazel/rules/rules_score:rules_score.bzl",
    "assumed_system_requirements_spn",
    "component_requirements_spn",
    "feature_requirements_spn",
)

assumed_system_requirements_spn(
    name = "asr",
    needs = ["//docs:needs_json"],  # tailored stkh_req of this repo
)

feature_requirements_spn(
    name = "feat_reqs",
    feat_id = "feat__my_feature",
    needs = ["//docs:needs_json"],
    deps = [":asr"],
)

component_requirements_spn(
    name = "comp_reqs",
    comp_id = "comp__my_component",
    needs = ["//my/component:needs_json"],
)
```

**`bazel build`** — converts the `stkh_req`, `feat_req` and `comp_req` needs of the
stakeholder, feature and component requirements kept in this repository with
`lobster_sphinx_needs` into the same LOBSTER items as `lobster-trlc` produces for
TRLC records, and renders a plain RST table. Each macro emits the domain
provider of its TRLC counterpart, so `component` and `dependable_element` accept
it. `feat_id` / `comp_id` keep the needs whose `satisfied_by` link names that
feature/component. Every converted `stkh_req` is an ASR the element must cover, so
the needs of `assumed_system_requirements_spn` must hold only the stakeholder
requirements tailored to the repository. Needs imported from other projects
(`is_external`, as in a full Needs export) are skipped. Selecting no need fails the build.
`derived_from` links become traces (version filter `[version==N]` only); `covers`
links are not traced. The conversion rules live in
`lobster/config/lobster_sphinx_needs.yaml`.

`needs` takes JSON files or tree artifacts containing `needs.json` (for score_docs_as_code,
use the public `//pkg:needs_json` target); `docs_bundles` takes public `docs()` or `docs_bundle` targets
and converts each bundle's own Needs inventory. `sphinx_modules` takes the generated
`_needs` targets from `sphinx_module` and converts their own `needs.json`. `deps` of
`feature_requirements_spn` names the `assumed_system_requirements_spn` it derives
from, which keeps the ASRs reachable from the feature requirements as with TRLC.
Use `image_srcs` for diagrams referenced by need descriptions. `source_root` prefixes source
locations exported by Sphinx (default `docs`).

Use `docs_bundles = ["//docs:my_bundle"]` rather than naming the bundle's private
`.__internal__.needs_local` target. This does not change `needs` label handling.

The needs are expected to be validated by Sphinx-Needs (score_docs_as_code
metamodel); no TRLC checks run on them, so the `dependable_element` ASIL coverage
and version-pin checks skip them. The targets do not emit `TrlcProviderInfo`: they
cannot be `deps` of TRLC requirement targets nor `safety_measures`, and TRLC
records cannot trace to them or vice versa. AoUs stay TRLC (`assumptions_of_use`).

`rst_to_trlc` remains as deprecated compatibility API and prints a warning; removal is planned for
the next major release. Use `*_spn` for requirements authored in Sphinx-Needs.

---

## `architectural_design`

```starlark
architectural_design(
    name = "my_design",
    package = "my_design_api",
    static = ["component.puml"],
    dynamic = ["sequence.puml"] + glob(["subdiagrams/*.iuml"]),  # .iuml: optional fragments
    public_api = ["api.puml"],
)
```

A `.iuml` file in any view is a fragment that `!include` directives of any view may name
(no `@startuml` needed). It must be a source file in the package of the target or below it, as
must every `.puml` of a view that holds fragments.
A directive's path is relative to the directory of the file holding it, e.g.
`!include subdiagrams/x.iuml`. Fragments are neither parsed on their own nor documented;
they stage beside the diagrams so Sphinx renders the include. Errors inside one name its
own file and line. Not supported by `unit_design`.

**`bazel build`** — runs `puml_parser` on every `.puml` file, producing:
- a `.fbs.bin` FlatBuffers binary (diagram AST) — consumed by validation/core checks
- a `public_api.trlc` — one `ScoreReq.ApiMethod` record per public method (all
  overloads) and per free function of the `public_api` class diagrams (other
  diagram kinds in `public_api` fail the build; attributes, enums, typedefs and
  non-public members yield no record). The `package` attribute names its TRLC
  package and is required with `public_api`. Provided as `TrlcProviderInfo`, so
  `failure_modes(deps = [...])` can reference the records

`lobster-trlc` runs on `public_api.trlc` and the result flows through
`public_api_lobster_files` for failure-mode traceability. Reports show the
generated `public_api.trlc` as item location, not the `.puml` source.
When `public_api` is set, `<name>_public_api_trlc_test` also runs
`trlc --verify` on the generated API records, independent of any `failure_modes`.
Validation findings do not fail the build; unparsable diagrams still do.
`bazel build //pkg:<name>` outputs the staged documentation sources,
`public_api.trlc` and its lobster file.

**`bazel test`** — runs the `architectural-design` validation profile on the
FlatBuffers. `release` fails on findings; `development` reports warnings and
passes. Building or testing a `dependable_element` does not run this verdict,
but a `release` element rejects `development` designs. Run `bazel test //...`
(or the design labels) before release.

**Breaking changes:**

- `architectural_design` is a test rule (kind `_architectural_design_test`) and
  always testonly. The `testonly` argument is deprecated and ignored; it is
  removed in 4.0.0.
- `failure_modes`, `fault_trees` and `safety_analysis` default to
  `testonly = True`, as they depend on an `architectural_design`.
- `ArchitecturalDesignInfo.validation_logs` is deprecated and always empty; it
  is removed in 4.0.0. Read findings from `bazel test` output.

---

## `unit`

```starlark
unit(
    name = "my_unit",
    unit_design = [":my_design"],
    implementation = [":my_lib"],
    tests = [":my_tests"],
    test_specs = [":my_test_spec"],  # optional
)
```

**`bazel build`** — parses implementation targets and provides design + test
references through `UnitInfo`. When a component or docs target consumes unit
evidence, attached tests run through `gtest_report` to produce XML. Validation
findings do not fail the build; C++ parse errors still do in `release`.

**`bazel test`** — runs the unit's design-vs-implementation validation.
`release` fails on findings; `development` reports warnings and passes. This
does not run the attached test targets; Bazel runs those when selected directly.
Building or testing a `dependable_element` does not run its units' verdicts, but a
`release` element rejects `development` units. Run
`bazel test //...` (or the unit labels) before release.

**Breaking changes:**

- `unit` is a test rule (kind `_unit_test`) and always testonly. The `testonly`
  argument is deprecated and ignored; it is removed in 4.0.0.
- `bazel build //pkg:<unit>` now yields only the validation test executable.
  The gtest XML and class FlatBuffers are produced for consumers (component,
  docs), not as outputs of the unit target.
- `UnitInfo.validation_log` is deprecated and always `None`; it is removed in
  4.0.0. Read findings from `bazel test` output.

---

## `test_specification`

```starlark
test_specification(
    name = "my_test_spec",
    src = "my_test_spec.rst",
)
```

A formal test specification in RST (Test Goal, Test Focus, Test Steps). A test
case references it with `RecordProperty("test-spec", "//pkg:my_test_spec")`
instead of Given/When/Then; the parsed content is recorded in the coverage lock.

**`bazel build`** — validates the RST format and fails on a malformed file.

---

## `component`

```starlark
component(
    name = "my_component",
    requirements = [":my_comp_reqs"],
    components = [":unit_a", ":unit_b"],
    tests = [],
)
```

**`bazel build`** — aggregates `UnitInfo` / nested `ComponentInfo` providers
and collects requirement + architecture + test lobster sources. The googletest
targets in `tests` run as build actions and are traced as the
"Integration Test" level; a Component Requirement is covered by a unit test or
a component test. A target without an executable (e.g. a `filegroup`) fails the
build, or is skipped with a warning at `maturity = "development"`.
`test_specs` takes the component tests' `test_specification` targets.

**`bazel test`** — runs the LOBSTER CI report of the component. With
`maturity = "development"` a failing check only prints a warning.

---

## `failure_modes` / `fault_trees` / `safety_analysis`

Three stages avoid a dependency cycle: the fault trees reference the failure
modes, and the safety analysis lists the failure modes, the assessments
(which reference the root causes) and the measures they list (AoUs, component
requirements).

```starlark
failure_modes(
    name = "my_failure_modes",
    srcs = ["failure_modes.trlc"],
    deps = [":my_design"],  # provides the ApiMethod records of FailureMode.interface
)

fault_trees(
    name = "my_fault_trees",
    srcs = ["fta.puml"],
    deps = [":my_failure_modes"],
)

assumptions_of_use(
    name = "my_aou",
    srcs = ["aous.trlc"],
)

safety_analysis(
    name = "my_safety_analysis",
    assessments = ["assessments.trlc"],
    failure_modes = [":my_failure_modes"],
    fault_trees = ":my_fault_trees",
    safety_measures = [":my_aou"],
)
```

**`bazel build` (`failure_modes`)** — runs `lobster-trlc` on the `FailureMode`
records.

**`bazel build` (`fault_trees`)** — extracts FTA events from `.puml` diagrams
into `fta_events.trlc` (generated `RootCause` records, usable via the target's
`TrlcProviderInfo`) and runs `lobster-trlc` on the root causes.

**`bazel build` (`safety_analysis`)** — generates `safety_analysis.rst` (failure
modes with their root causes, assessments and measures, fault trees) and runs
`lobster-trlc` on the assessments. Raw `.trlc` files in `assessments` may only
hold `RootCauseAssessment` records; a root cause whose failure mode is not in
`failure_modes`, an assessment of an unknown root cause, a measure outside
`safety_measures` and a root cause in several assessments fail the build.
Build-only; traceability validation is done by the wrapping
`dependability_analysis` test. The `dependable_element` derives its own AoUs
from the `assumptions_of_use` targets passed as `safety_measures`.

---

## `glossary`

```starlark
glossary(
    name = "project_glossary",
    srcs = ["docs/glossary.rst"],
)
```

**`bazel build`** — collects glossary `.rst` sources and publishes them
through `SphinxSourcesInfo` so `dependable_element` can include terminology
sections in generated HTML documentation.

Example glossary source (`.rst`):

```rst
Glossary
========

.. glossary::

    integrity level
        ASIL rating (QM, A, B, C, D) indicating required safety rigor.

    component
        Software unit with defined interfaces, implementation, and tests.
```

Example term usage in requirements (`.trlc`):

```trlc
ScoreReq.FeatReq FEAT_001 {
    description = "The :term:`component` shall satisfy all :term:`feature requirements` assigned to integrity level B."
    safety = ScoreReq.Asil.B
    derived_from = [MyPkg.ASR_001@1]
    version = 1
}
```

Typical usage is to pass glossary targets into `dependable_element`:

```starlark
dependable_element(
    name = "my_seooc",
    # ...
    glossary = [":project_glossary"],
)
```

---

## `dependability_analysis`

```starlark
dependability_analysis(
    name = "my_da",
    safety_analysis = [":my_safety_analysis"],
    arch_design = ":my_design",
)
```

**`bazel build`** — collects `.lobster` files from all sub-analyses and
architectural design, expands the `lobster_sa.conf` template, and runs
`lobster-ci-report` to produce a traceability report JSON + HTML.

**`bazel test`** — asserts that `lobster-ci-report` exits with code 0
(all traceability links are satisfied). This is the primary
**safety-analysis traceability gate**.

```bash
bazel test //examples/seooc:sample_dependability_analysis
```

---

## `dependable_element`

```starlark
dependable_element(
    name = "my_seooc",
    description = "My safety element",
    integrity_level = "B",
    requirements = [":feat_reqs"],
    architectural_design = [":my_design"],
    dependability_analysis = [":my_da"],
    components = [":my_component"],
    glossary = [":project_glossary"],
    tests = [],
)
```

**`bazel build`** — generates a complete HTML documentation zip via Sphinx.
Internally:
1. `_dependable_element_index` generates an `index.rst` aggregating all
    artifacts, runs validation/core architecture checks as a subrule, and
   produces a DE-level LOBSTER report (`lobster_de.conf` template covering
   Feature Req → Component Req → Architecture → Public API → Failure Modes).
   It also validates sequence refinement across all architectural designs
   and writes `<name>_index/diagram_links.json` (a separate
   `validation_cli --links-only` action): the element and call links
   the `clickable_plantuml` Sphinx extension injects into the diagrams.
   Call links lead only to refinements that pass the zoom check.

2. `sphinx_module` compiles all RST sources + diagrams into an HTML zip.

**`bazel test`** — runs the LOBSTER CI report embedded in the index rule.
Unit and component tests run as build actions of the `unit` and
`component` targets, so their results feed the report; `bazel test` of the
element does not run them as test targets. With `maturity = "development"`
a failing traceability check only prints a warning instead of failing the
test.

```bash
bazel build //examples/seooc:safety_software_seooc_example   # HTML zip
bazel test  //examples/seooc:safety_software_seooc_example   # all tests
```

---

## Build-Time Verbosity

Rules that invoke rules_score tools read the shared `verbosity` build setting.
Pass it as a Bazel flag after the build target:

```bash
bazel build //bazel/rules/rules_score/examples/seooc/design:sample_seooc_design \
    --//bazel/rules/rules_score:verbosity=trace
```

Supported values are `warn`, `info`, `debug`, and `trace`. The default is
`warn`.
