<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# SysML v2 infrastructure

This package integrates the upstream [SysML toolkit](https://github.com/Open-MBEE/sysml-toolkit)
CLI and native Rust SDK with Bazel. An SDK-backed adapter exports architecture to the shared
component metamodel and interface operations to the class metamodel.
It does not wire SysML models into SCORE architecture rules.

## Architecture adapter

`//sysmlv2:architecture_adapter` (also available as `//sysmlv2/adapter:adapter`) consumes
SysML/KerML source and a library containing the SCORE vocabulary, not toolkit JSON exports.

### Quick start

From the repository root:

```sh
bazel build //sysmlv2:score_architecture_library

bazel run //sysmlv2:architecture_adapter -- \
  --component-design "$PWD/sysmlv2/integration_test/cases/adapter/architecture_hierarchy/arch_design.sysml" \
  --library "$PWD/bazel-bin/sysmlv2/score_architecture_library/lib" \
  --output-dir "$PWD/out"
```

### Bazel inputs and outputs

[`sysmlv2_architecture`](tool.bzl) accepts SysML/KerML files and filegroups in
`component_design` and `api_design`; at least one group must be nonempty:

```starlark
load("@score_tooling//sysmlv2:tool.bzl", "sysmlv2_architecture", "sysmlv2_library")

filegroup(
    name = "model_sources",
    srcs = ["definitions.sysml", "root.sysml"],
)

sysmlv2_library(
    name = "model_library",
    include_score_vocabulary = True,
)

sysmlv2_architecture(
    name = "architecture",
    component_design = [":model_sources"],
    library = ":model_library",
)
```

`include_score_vocabulary = True` adds the bundled SCORE vocabulary; no local copy is needed.

The SDK parses both groups and the library in one session. Each group supplies only its own
projection entry points; references and inherited members may come from either group or the library.
The same file may belong to both groups and is parsed once.

Standalone CLI arguments correspond to the two projections:

| Projection | Input | FlatBuffer filename | JSON filename |
|------------|-------|---------------------|---------------|
| Component | `--component-design` | `arch_design.comd` | `arch_design.json` |
| API | `--api-design` | `api_design.clsd` | `api_design.json` |

Repeat input flags for multiple files. `--output-dir` is required and is created if missing.
Each configured projection writes its FlatBuffer and JSON to that directory using fixed filenames.
Use separate directories for independent conversions.

Bazel uses a separate output directory named after each target:

| Artifact | Filename | Output group |
|----------|----------|--------------|
| Component diagram | `<target>/arch_design.comd` | `arch_design` |
| Component JSON | `<target>/arch_design.json` | `component_metamodel` |
| API diagram | `<target>/api_design.clsd` | `api_design` |
| API JSON | `<target>/api_design.json` | `api_metamodel` |

Output groups select artifacts independently of their filenames; `api_design` selects `api_design.clsd`.
Default outputs contain all configured projections' FlatBuffers, excluding JSON.

Outputs follow configured input groups, not inferred model contents. Only configured groups declare
outputs; an empty projection produces a valid empty diagram when the other projection has entities.
If neither projection has exportable elements, conversion fails.

To run `//validation/core:validation_cli` with `--profile architectural-design`, list
`arch_design.comd` under `component_diagrams` and `api_design.clsd` under
`internal_api_diagrams` in its input JSON. These are validator input keys, not Bazel output groups;
the API projection currently exports internal interfaces.

### Supported scope and limitations

- Part usages export as ordinary or SCORE-classified components, with optional explicit typing.
  Part definitions supply types and inherited members; they are not automatically instantiated.
- Public API bindings are supported only on SEooCs. Internal APIs support bindings and method signatures,
  not interface data members or action execution bodies.
- Interface port definitions may be declared in packages/namespaces or architectural part usages,
  but not inside part definitions. Port usages inside part definitions are supported.
- Multiple explicit part typings, recursive composition, non-composite child parts, and unsupported
  architecture features are rejected.
- Public API operations, general connections, and maturity handling are unsupported.

Binary internal-port connections are checked in parts, packages/namespaces, and the global scope.
They require exported endpoints with the same original contract and opposite roles.

Detailed input/output rules and examples:

- [Component mapping](adapter/docs/component_mapping.md): classification, instance paths, inheritance,
  interface bindings, connections, and rejected constructs.
- [Class mapping](adapter/docs/class_mapping.md): operations, parameters, names, visibility,
  return values, types, and multiplicities.

### Diagnostics and source locations

SDK semantic checks run before either projection. Unresolved user references and semantic errors
fail conversion; mapping support errors are reported only after the model passes those checks.
SDK warnings and unresolved library references are reported, including the pinned standard
library's known unresolved unit references.

Each entity and relation retains its declaration's original filename and line, including library
contracts and inherited members. Line `0` means no declaration site is available. The COMD graph's
`source` is unset. Diagram names are unset: component JSON uses null and API class JSON an empty string.

## Libraries

`//sysmlv2:score_architecture_library` provides the pinned standard library plus the bundled
SCORE architecture vocabulary, ready for adapter conversion.

`//sysmlv2:standard_library` produces the complete standard library's `lib/`
directory and an adjacent `prepared/` snapshot.
The toolkit reuses the snapshot; Bazel caches its preparation action.
Do not set `SYSMLV2_LIB_CACHE=off`, which also disables snapshot reads.

[`sysmlv2_library`](tool.bzl) automatically includes the complete pinned standard
library (Kernel, Systems, and Domain libraries). `srcs` specifies only project
extensions; omit it for a standard-library-only snapshot:

```starlark
load("@score_tooling//sysmlv2:tool.bzl", "sysmlv2_library")

sysmlv2_library(
    name = "my_library",
    srcs = ["vocabulary.sysml"],
)
```

Set `include_score_vocabulary = True` for SCORE architecture libraries. It defaults to `False`
for generic SysML use. The bundled [SCORE vocabulary](score_architecture.sysml) is added alongside
any project extensions in `srcs`; do not also add a copied definition of the same vocabulary.

`srcs` also accepts other `sysmlv2_library` targets. Their original sources, including any enabled
SCORE vocabulary, are
merged transitively and deduplicated, producing one library directory and snapshot
for the combined target rather than nesting existing output directories.

Staging uses Aspect's `copy_to_directory` tool and preserves repository-relative paths.
Repository names are not included; different files with the same destination
path cause a build error rather than overwriting one another.
Pass the generated directory through `--lib` for the toolkit CLI or `--library` for
the architecture adapter. Include every library the model needs; standalone CLI calls
do not add a library automatically.

## Optional toolkit operations

Choose a check or JSON export as needed; these are not prerequisite steps for adapter conversion.
The round-trip check uses an exported model.

`rules_multitool` selects the static binary for the execution platform.
Use `//sysmlv2:sysmlv2` in actions and test data, and `//sysmlv2:sysmlv2_cwd`
with `bazel run` to resolve relative paths from the calling directory.
No sysroot is required for the prebuilt CLI.

### Setup

From the repository root, run setup in the same shell as the selected operation.
`bazel run` builds the CLI automatically; only the library needs an explicit build:

```sh
bazel build //sysmlv2:standard_library
export SYSMLV2_CACHE_DIR=/dev/null/sysmlv2
export SYSMLV2_AMBIENT=off
```

### Check a model

```sh
bazel run //sysmlv2:sysmlv2_cwd -- check --strict \
  --lib bazel-bin/sysmlv2/standard_library/lib \
  sysmlv2/integration_test/cases/toolkit/standard_library/model.sysml
```

`check --strict` is an upstream model check, not SCORE architecture validation.

### Export model JSON

```sh
bazel run //sysmlv2:sysmlv2_cwd -- convert \
  sysmlv2/integration_test/cases/toolkit/standard_library/model.sysml --to full-json \
  --lib bazel-bin/sysmlv2/standard_library/lib -o model.json
```

Full model JSON contains user elements, derived properties, implied relationships, and references
to library IDs without embedding the complete library. Use `--to compact-json` for a smaller
model export without the derived properties and implied relationships.

### Export library JSON

```sh
bazel run //sysmlv2:sysmlv2_cwd -- convert --library --to compact-json \
  --lib bazel-bin/sysmlv2/standard_library/lib -o library.json
```

Library JSON contains the definitions needed to resolve model JSON's library references.

### Round-trip check

After exporting `model.json`, manually check the toolkit's JSON-to-text conversion:

```sh
bazel run //sysmlv2:sysmlv2_cwd -- convert model.json --to text \
  --lib bazel-bin/sysmlv2/standard_library/lib -o roundtrip.sysml

bazel run //sysmlv2:sysmlv2_cwd -- check --strict roundtrip.sysml \
  --lib bazel-bin/sysmlv2/standard_library/lib
```

This upstream feature check is not part of the integration suite. It does not
prove semantic equivalence; external custom-library type names may not be
restored by the pinned toolkit.

## Tests

Run all package tests from the repository root:

```sh
bazel test //sysmlv2:architecture_adapter_test \
  //sysmlv2/adapter:hierarchy_adapter_test \
  //sysmlv2/integration_test/...
```

For focused integration checks, run either the toolkit or adapter cases:

```sh
bazel test //sysmlv2/integration_test/cases/toolkit/...
bazel test //sysmlv2/integration_test/cases/adapter/...
```

The shared [test macros](integration_test/test_rules.bzl) use the default Rust test harness.
The runner fails if neither a source check nor a metamodel comparison is configured.

- `sysmlv2_source_test` runs toolkit `check --strict` against standard or custom libraries.
  It defaults to the shared standard library; set `library` for project extensions.
- `sysmlv2_adapter_test` compares one built `sysmlv2_architecture` metamodel with an `expected`
  JSON golden, selecting `view = "component"` or `"class"`. It does not rerun the adapter CLI
  or add a separate toolkit check. A conversion may configure both groups; each test compares one golden.

Coverage is representative, not full language conformance. Integration cases do not check raw
toolkit JSON exports, library packaging, or run architecture validators.

### Code layout

The CLI is [main.rs](main.rs). The adapter separates [orchestration](adapter/src/adapter.rs),
[SDK queries](adapter/src/model.rs), [component mapping](adapter/src/component.rs), and
[class mapping](adapter/src/class.rs), with a [public entry point](adapter/src/lib.rs).
`Architecture.components` contains the component graph; `Architecture.api` contains the API class diagram.
[Adapter tests](adapter/tests/adapter_test.rs), [component tests](adapter/tests/component_test.rs),
and [class tests](adapter/tests/class_test.rs) use that public API and share one Rust test target.

## Pinned dependencies

- Toolkit: v0.13.1, static musl Linux x86_64 and aarch64 binaries, downloaded with SHA-256 verification
  from [`sysmlv2.lock.json`](sysmlv2.lock.json).
- Rust SDK: the same v0.13.1 source, pinned in [`MODULE.bazel`](../MODULE.bazel), built with Rust 1.97.
  [`sdk.BUILD`](sdk.BUILD) exposes the syntax, model, CBOR, and transform crates.
- Standard libraries: official SysML-v2-Release 2026-10, commit
  `15e8a465123a86a928d0021febdcaddcd8294679`. [`stdlib.bzl`](stdlib.bzl) downloads ten `.kpar` packages
  and `LICENSE` with SHA-256 verification (about 257 KiB total) and extracts the standard source layout.
  Sources remain unchanged and the library directory retains their EPL-2.0 `LICENSE`; see
  [`NOTICE`](../NOTICE).

### Upgrade procedure

When upgrading the toolkit, update its archive path, URL, and digest in
[`sysmlv2.lock.json`](sysmlv2.lock.json), and update the separate `sysmlv2_sdk` source pin
(archive prefix, URL, and digest) in [`MODULE.bazel`](../MODULE.bazel) to the same release.
Update [`sdk.BUILD`](sdk.BUILD) if the SDK's crate layout or dependencies change.
For the standard library, update the commit, package paths/digests, and license digest in
[`stdlib.bzl`](stdlib.bzl), along with [root NOTICE](../NOTICE).
Run `bazel mod deps`, retain the updated module lockfile, and rerun package tests for either change.
Review SDK metamodel golden changes when upgrading the toolkit or changing architecture fixtures.
