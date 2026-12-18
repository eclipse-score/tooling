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
CLI with Bazel. It does not implement a parser or connect SysML models to
SCORE architecture rules, metamodels, or consistency validators.

## Pinned dependencies

- Toolkit: v0.13.1, static musl Linux x86_64 and aarch64 binaries, downloaded with SHA-256 verification from
  [`sysmlv2.lock.json`](sysmlv2.lock.json).
- Standard libraries: official SysML-v2-Release 2026-10, commit
  `15e8a465123a86a928d0021febdcaddcd8294679`. [`stdlib.bzl`](stdlib.bzl) downloads
  ten `.kpar` packages and `LICENSE` with SHA-256 verification (about 257 KiB total)
  and extracts them into the standard source layout. Sources remain unchanged and retain
  their EPL-2.0 license; see [`NOTICE`](../NOTICE).

`rules_multitool` selects the static binary for the execution platform.
Use `//sysmlv2:sysmlv2` in actions and test data, and `//sysmlv2:sysmlv2_cwd`
with `bazel run` to resolve relative paths from the calling directory.
No sysroot is required; the toolkit is not compiled from source here.

## Run

From the repository root:

```sh
bazel build //sysmlv2:sysmlv2 //sysmlv2:standard_library
export SYSMLV2_CACHE_DIR=/dev/null/sysmlv2
export SYSMLV2_AMBIENT=off

bazel run //sysmlv2:sysmlv2_cwd -- check --strict \
  --lib bazel-bin/sysmlv2/standard_library/lib \
  sysmlv2/integration_test/cases/standard_library/model.sysml

bazel run //sysmlv2:sysmlv2_cwd -- convert \
  sysmlv2/integration_test/cases/standard_library/model.sysml --to full-json \
  --lib bazel-bin/sysmlv2/standard_library/lib -o model.json

bazel run //sysmlv2:sysmlv2_cwd -- convert --library --to compact-json \
  --lib bazel-bin/sysmlv2/standard_library/lib -o library.json
```

Model JSON contains user elements and references to library IDs; library JSON
contains the library definitions needed to resolve those references.
`check --strict` is an upstream model check, not SCORE architecture validation.

Full model JSON includes derived properties and implied relationships without
embedding the complete library. Use `--to compact-json` instead for a smaller
model export without these additions.

### Optional round-trip check

After generating `model.json` above, manually check the toolkit's JSON-to-text
conversion:

```sh
bazel run //sysmlv2:sysmlv2_cwd -- convert model.json --to text \
  --lib bazel-bin/sysmlv2/standard_library/lib -o roundtrip.sysml

bazel run //sysmlv2:sysmlv2_cwd -- check --strict roundtrip.sysml \
  --lib bazel-bin/sysmlv2/standard_library/lib
```

This upstream feature check is not part of the integration suite. It does not
prove semantic equivalence; external custom-library type names may not be
restored by the pinned toolkit.

## Library selection

`//sysmlv2:standard_library` produces the complete standard library's `lib/`
directory and an adjacent `prepared/` snapshot.
The library directory includes the upstream EPL-2.0 `LICENSE`.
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

`srcs` also accepts other `sysmlv2_library` targets. Their original sources are
merged transitively and deduplicated, producing one library directory and snapshot
for the combined target rather than nesting existing output directories.

Staging uses Aspect's `copy_to_directory` tool and preserves repository-relative paths.
Repository names are not included; different files with the same destination
path cause a build error rather than overwriting one another.
Pass the generated directory through `--lib`; include every library the model
needs. Standalone CLI calls do not add a library automatically.

## Validation and upgrades

```sh
bazel test //sysmlv2/integration_test/...
```

Integration tests exercise library staging, full model JSON, model/library references,
and project vocabularies.
They check representative compatibility, not full language conformance.

Each [model case](integration_test/cases) contains a model, expected full JSON,
and a BUILD target using the shared [test macro](integration_test/test_rules.bzl).
The macro uses the shared standard library by default; set `library` for project extensions.
Tests normalize model IDs before comparison and check references against compact
library exports.

```sh
bazel run //sysmlv2/integration_test/cases/standard_library:test_standard_library -- --update
```

The runner compares the golden by default; `bazel run ... -- --update` updates it.

When upgrading the toolkit, update its archive path, URL and digest together.
When upgrading the standard library, update its commit, package paths and digests in
[`stdlib.bzl`](stdlib.bzl), the license digest, and
[root NOTICE](../NOTICE) together. Run `bazel mod deps`, retain the updated module lockfile,
and rerun the package tests for either change.
Review expected JSON changes when upgrading the toolkit or changing model fixtures.
