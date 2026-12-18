<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Validation Core

`validation/core` provides the shared Rust library and CLI used to validate
consistency between Bazel architecture data and PlantUML-derived models.

The package contains two public targets:

| Target | Kind | Purpose |
|--------|------|---------|
| `//validation/core:validation` | `rust_library` | Shared readers, models, and validators |
| `//validation/core:validation_cli` | `rust_binary` | CLI entrypoint that dispatches the selected validation profile |

## What It Validates

The current implementation supports these validation flows:

1. `BazelComponent`: compares the indexed Bazel build graph with the indexed
   PlantUML component-diagram structure.
2. `ComponentInternalApi`: checks that every component-diagram interface is
  declared by the Internal API diagram.
3. `ComponentSequence`: checks that component-diagram unit ids, shared
  interface relations, and sequence-diagram function-call connections stay in
  sync. Sequence participants are matched by uid.
4. `SequenceInternalApi`: checks that Internal API methods are exercised by
  sequence interactions. When component input is also available, it uses that
  component context to check sequence function names against related shared
  interfaces.
5. `SequencePublicApi`: checks that calls from an actor to the SEooC and
  callbacks to an actor use public API interfaces and methods.

The CLI dispatches to the selected validation profile. Each profile owns its
input schema, reads the models it needs, and runs the validators that are
available for those profile inputs.

## Layering

The crate is intentionally split into three layers:

- `readers/`: deserialize raw input files.
- `models/`: normalize those inputs into indexed structures used by
  validations.
- `validators/`: compare prepared model/index structures and accumulate
  `Errors`.

`src/main.rs` is the orchestration boundary. It reads CLI arguments, dispatches
to the selected profile, merges validator results, and optionally writes a
validation log.

This keeps validators focused on comparison logic instead of file loading or
model construction.

Sequence validation consumes structured labels without reparsing text.

Bare calls and calls with `()` share an empty `Listed` argument list. Callback
arity checks count both as zero arguments; refinement projects both to `None`
and leaves argument matching unconstrained. Malformed labels cannot refine calls.

## Inputs

The CLI accepts a validation profile and a JSON input bundle:

- `--profile`: validation scenario to run. Named profiles such as `architectural-design` select validators in the Rust validation layer.
- `--inputs`: JSON file containing the input paths for the selected profile.
- `--sarif-output`: optional; writes the findings as SARIF 2.1.0, replacing the file
  atomically. In a Bazel test it defaults to `validation.sarif` among the test's
  undeclared outputs (`bazel-testlogs/<package>/<name>/test.outputs`).
- `--links-output`: optional; writes the diagram links (`diagram_links.json`)
  for clickable diagrams in the docs. Only with `dependable-element`; the file
  is written even when validation fails. Call links lead only to refinements
  that pass the refinement check.
- `--links-only`: optional; with `--links-output`, writes the links without
  validating and without a report. It conflicts with `--output`,
  `--sarif-output` and `--warn-on-errors`.

Supported profiles:

| Profile | Status | Input schema | Validation scope |
|---------|--------|--------------|------------------|
| `architectural-design` | Supported | `ArchitecturalDesignInputs` | Design consistency |
| `dependable-element` | Supported | `DependableElementInputs` | Bazel architecture consistency |
| `unit` | Supported | `UnitInputs` | Unit design/implementation consistency |

Profile validators:

A validator runs only when all of its inputs are given; missing inputs skip it.

`architectural-design`:
- `validate_component_anchoring` (component)
- `validate_component_sequence` (component, sequence)
- `validate_component_internal_api` (component, internal API)
- `validate_component_public_api` (component, public API)
- `validate_sequence_internal_api` (sequence, internal API)
- `validate_public_api_callbacks` (public API)
- `validate_sequence_public_api_boundary` (sequence, public API)

`dependable-element`:
- `validate_bazel_component`
- `validate_sequence_refinement` (zoom, same-level detail and `arch-ref`
  fragments across designs)

`unit`:
- `validate_class_design_implementation`
- `validate_class_design_sequence`

Validators may also emit warnings (e.g. deprecations). They are printed and
appended to the log but never fail the run.

Each profile owns its own input schema.

`dependable-element`:

```json
{
  "architecture": "path/to/architecture.json",
  "component_diagrams": ["path/to/component.fbs.bin"],
  "sequence_diagrams": ["path/to/sequence.fbs.bin"],
  "link_diagrams": ["path/to/public_api.fbs.bin"]
}
```

`sequence_diagrams` are the dynamic views of all architectural designs.
`link_diagrams` (public API, internal API, unit designs) only take part in the
diagram links.

`diagram_links.json`:

```json
{
  "version": 1,
  "element_links": [
    {"source": "a/overview.puml", "alias": "comp", "target": "a/comp.puml"}
  ],
  "call_links": [
    {"source": "a/seq.puml", "line": 20, "method": "Get", "targets": ["b/detail.puml"]}
  ]
}
```

An element link points from an alias in a diagram to the diagram that defines
the element. A call link points from a call to the diagrams that refine it
(`docs/specifications/sequence_refinement.md`).

`architectural-design`:

```json
{
  "component_diagrams": ["path/to/component.fbs.bin"],
  "sequence_diagrams": ["path/to/sequence.fbs.bin"],
  "internal_api_diagrams": ["path/to/internal_api.fbs.bin"],
  "public_api_diagrams": ["path/to/public_api.fbs.bin"]
}
```

All keys are optional; unknown keys are rejected.

`unit`:

```json
{
  "design_classes": ["path/to/design_class.fbs.bin"],
  "sequence_diagrams": ["path/to/design_sequence.fbs.bin"],
  "implementation_classes": ["path/to/implementation_class.fbs.bin"]
}
```

Bazel rules declare the profile and provide the input bundle. The Rust
validation layer decides which validators belong to the selected profile and
maps the profile inputs to those validators.

The architecture JSON maps full Bazel labels to entries containing their own
required `design_name` and optional `units` and `components` lists. Child references
contain a `label` and `design_name`. Matching uses the entity design name and
the full parent design path. Duplicate sibling names are checked within each
actual parent target, identified by its label. A shared component is matched
under every containing design path. Conflicting component paths are excluded
from downstream matching diagnostics to avoid cascading errors. An entry without
its own `design_name` is rejected when reading the JSON.

## Findings

Each failure is a finding: a rule id, a message (a title, fields and a fix) and the
source locations it concerns. The report lists the findings numbered.

Exit codes of the CLI:

| Code | Meaning |
|------|---------|
| 0 | No findings, or findings under `--warn-on-errors` (printed with a `warning:` prefix) |
| 1 | Findings |
| 2 | The tool could not run: bad arguments, unreadable inputs, unwritable outputs, internal error |

Before, every failure exited with 1. The SARIF log (`--sarif-output`) records the exit
code in its invocation and reports a tool error as a notification. Results have level
`error`, or `warning` under `--warn-on-errors`. A finding about the Bazel graph (an invalid
label, multiple roots, a missing entry, a duplicate, an empty composition, a target missing
in the diagram) is placed at the `BUILD` file of the package of the Bazel label it names
(`pkg/BUILD`, or `../repo/pkg/BUILD` for an external repository). A finding without a label
or source file (no root) has no location. The generated `--inputs` bundle is never a location.

Rule ids have the form `<checker>.<kind>` in kebab-case and are stable. The checker is the
validator that reports (`component-anchoring`, `component-sequence`,
`component-internal-api`, `component-public-api`, `sequence-internal-api`,
`sequence-public-api`, `sequence-refinement`, `public-api-callback`,
`class-implementation`, `class-sequence`, `bazel-architecture`, `bazel-component`) or the
model that is read (`component-model`, `sequence-model`, `class-model`).

The Rust API of the `validation` crate (`ValidationResult`, `ErrorBuilder`, `Finding`) is
internal to this repository and not stable.

## Class Design Validation Semantics

For `unit`, the design constrains the implementation; this is not C++ call resolution.

See the [class design implementation specification](https://eclipse-score.github.io/tooling/latest/development/validator_specs/class_design_implementation.html)
for detailed rules and current limitations.

## Run

Build the CLI:

```bash
bazel build //validation/core:validation_cli
```

Run it directly:

```bash
bazel run //validation/core:validation_cli -- \
    --profile dependable-element \
    --inputs path/to/validation_inputs.json \
    --output path/to/validation.log
```

Run unit tests:

```bash
bazel test //validation/core:validation_test
```

## Architectural Overview

PlantUML source diagrams for the current design are stored in:

- `docs/assets/validation_core_overview.puml`
- `docs/assets/validation_core_flow.puml`

The first diagram shows the static module responsibilities. The second shows
the runtime flow from CLI input parsing to validator execution and result
aggregation.
