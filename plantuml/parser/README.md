<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# PlantUML Parser

The PlantUML Parser is a multi-file parser that processes PlantUML diagram files and converts them into structured data for traceability and architectural analysis. It handles preprocessing of include directives, supports multiple diagram types (Class, Sequence, Component), and generates FlatBuffers binary output for further downstream processing.

---

## What It Does

The parser takes `.puml` source files as input and produces:

- **FlatBuffers binary** (`.fbs.bin`) — primary structured output for downstream consumers
- **Public API TRLC** (`--api-output-file`) — one `ScoreReq.ApiMethod` record per public method (all overloads) and per free function of the class diagrams, in the TRLC package given by `--api-package`
- **Debug JSON** — raw and resolved ASTs when `--log-level debug` or higher is set


Rust-based parser that produces an AST for the following PlantUML diagram types:

- Class Diagram
- Sequence Diagram
- Component Diagram

The parser does not support the `allowmixing` directive or mixed-diagram syntax,
such as combining classes and use cases in one diagram.

Outputs are `.fbs.bin` FlatBuffers binaries (diagram AST).

## Usage

### Build:
```
bazel build //tools/plantuml/parser
```

### Run:
```
bazel run //tools/plantuml/parser -- [OPTIONS]
```

Options:

| Option | Description | Default |
|--------|-------------|---------|
| `--file <FILE>...` | One or more PUML files to parse (repeatable) | — |
| `--folders <DIR>` | Folder containing PUML files | — |
| `--log-level <error\|warn\|info\|debug\|trace>` | Logging verbosity | `warn` |
| `--diagram-type <component\|class\|sequence\|none>` | Diagram type hint | `none` |
| `--fbs-output-dir <DIR>` | Output directory for `.fbs.bin` FlatBuffers files | none (no output) |
| `--api-output-file <FILE>` | Output file for the public API TRLC (`ApiMethod` records of class diagrams); all inputs must be class diagrams; requires `--api-package` | none (no output) |
| `--api-package <NAME>` | TRLC package of the public API file (a TRLC identifier); requires `--api-output-file` | none |
| `--fta-output-dir <DIR>` | Treat all inputs as fault-tree diagrams and write the `RootCause` stub `fta_events.trlc` and the `fault_trees.json` listing what each diagram draws to this directory; requires `--fta-package` | none (no output) |
| `--fta-package <NAME>` | TRLC package of the generated FTA stub (a TRLC identifier); requires `--fta-output-dir` | none |
| `--fta-check` | Validate all fault-tree diagrams without writing artifacts. Duplicate aliases, root causes or gates disconnected from any failure-mode or transfer-out root, and partial trees unreachable from any failure mode are errors instead of warnings. Not combinable with `--fta-output-dir`, `--fta-package`, `--fbs-output-dir`, `--api-output-file`, `--source-name`, `--output-stem`, `--include-file` or `--include-source-name` | off |
| `--output-stem <STEM>` | Override the file stem used to name every output file for this run, instead of deriving it from the input file's own basename. Requires exactly one input file. | none (uses the input file's basename) |
| `--source-name <PATH>...` | Workspace-relative path embedded in the source locations and findings of each `--file`; give none or one per `--file`, in the same order. Not combinable with `--folders`. Also applies to fault-tree diagrams (`--fta-output-dir`, `--fta-check`). | the file's absolute path |
| `--include-file <FILE>...` | File that `!include` directives may name besides the diagrams (repeatable; `.puml` or `.iuml`). It is neither parsed as a diagram nor written as an output. Not combinable with `--fta-output-dir`. | none |
| `--include-source-name <PATH>...` | Workspace-relative path embedded in the source locations of each `--include-file`; give none or one per `--include-file`, in the same order. | the file's absolute path |
| `--sarif-output <FILE>` | Write the findings as SARIF 2.1.0 (see Findings below), also when the run fails; the file is replaced atomically | none (no output) |

At least one of `--file` or `--folders` is required. Inputs must have the `.puml`
extension; the same file given twice is an error.

A path in an include directive (`!include`, `!include_once`, `!include_many`, `!includesub`)
is relative to the directory of the file holding it, as in PlantUML, and must name an
`--include-file`: a file that is not declared is never read, and a diagram of the run cannot
be included. A directive that does not is an error naming its file and line, with a hint if a
file of the same path suffix is available. Source locations in the outputs and parse errors
name the file and line an included line was written at; in a diagram that defines
`!procedure`s they carry the line of the fully expanded text instead, and a warning says so.

All inputs of one run, whether from `--file` or `--folders`, are resolved together: per
diagram kind, the files form one group in which a top-level declaration with a body is
reparented onto the nested declaration it matches in another file, and a relation
endpoint unknown to its file resolves in the other files. Run separate invocations to
keep files apart.

Every file is parsed, and each one that fails is reported; resolution starts only if all
parse, and stops at its first error. The errors of all fault-tree diagrams are reported
together, with or without `--fta-check`. The exit code is 1 for errors in the diagrams and 2
if the tool itself cannot run (bad arguments, unreadable or unwritable files).

### Findings

Each error is a finding with a rule id, a message and a source location. The log has one
result per finding, at level `error`. A finding has no
location when the tool cannot name one; such a result is listed without one. The location
is the file and line of the user-written source (`--source-name`, else the path), never a
generated file. Findings about a fault-tree diagram have a line but no column.

Rule ids have the form `<checker>.<kind>` in kebab-case and are stable: an id is not
renamed or reused for another meaning. The checker is one of:

| Checker | Reports |
|---------|---------|
| `puml-parser`, `class-parser`, `component-parser`, `sequence-parser`, `activity-parser` | Unreadable files and syntax errors of a diagram; `puml-parser.unrecognized-diagram` and `puml-parser.wrong-diagram-kind` for a diagram no parser, or not the requested one, accepts |
| `puml-preprocessor` | `!include` and `!procedure` errors |
| `class-resolver`, `component-resolver`, `activity-resolver`, `sequence-resolver`, `puml-resolver` | Names that do not resolve, and duplicates, within a diagram kind or the group of files |
| `public-api` | A class diagram that does not yield a public API (`public-api.not-a-class-diagram`, `public-api.invalid-record-name`, `public-api.unsupported-operator`, `public-api.record-name-collision`) |
| `fta` | Fault-tree defects (for example `fta.dangling-root-cause`, `fta.dangling-transfer-gate`, `fta.invalid-transfer-alias`, `fta.transfer-cycle`, `fta.duplicate-transfer-alias`, `fta.transfer-label-mismatch`, `fta.duplicate-transfer-out`, `fta.unreachable-transfer-out`, `fta.root-cause-title-mismatch`); `fta.multiple-errors` is only the fallback for an aggregate without individual findings |

The `rules` of the log carry a short description of each id used.

The `rules_score` parse actions write a `.sarif` file next to their outputs in
`bazel-bin` (`<target>/static.sarif`, `dynamic.sarif`, `public_api.sarif`,
`fta_events.sarif`). The file is also in the `sarif` output group of `unit_design`,
`architectural_design`, `fault_trees` and `safety_analysis`:

```
bazel build --keep_going --output_groups=sarif //...
```

The output group is not aggregated over dependencies, so name every target (`//...` does).
Bazel keeps the file when the action fails, and `--keep_going` builds the other targets
regardless. With remote execution or `--remote_download_minimal`, the file of a failed
action may not be downloaded; add `--remote_download_outputs=all` to get it.

Example:
```
bazel run //tools/plantuml/parser -- \
    --file $PWD/tools/plantuml/parser/integration_test/component_diagram/simple_component.puml \
    --log-level trace \
    --diagram-type component \
    --fbs-output-dir $PWD/tools/plantuml/parser
```
## Architecture

The parser is organized into separate crate modules per diagram type:

```
puml_parser/
├── src/
│   ├── class_diagram/       # Class diagram parser (pest grammar → AST)
│   ├── component_diagram/   # Component diagram parser
│   ├── sequence_diagram/    # Sequence diagram parser (two-stage: syntax → logic)
│   └── ...                  # Shared utilities (parser_core, puml_utils)
puml_cli/                    # CLI entry point (clap-based)
```

Each diagram parser uses [pest](https://pest.rs/) PEG grammars to tokenize PlantUML input,
then builds a typed AST. The CLI (`puml_cli`) dispatches to the appropriate parser based on
`--diagram-type` or auto-detection.

Shared model and serialization crates are split by responsibility:

- `tools/metamodel/common` contains independent type and call models, reexported by class and sequence.
- `tools/metamodel/{class,component,sequence}` contains the logical diagram model types.
- `tools/serialization/flatbuffers/common` contains shared type/call schemas and generated crates.
- `tools/serialization/flatbuffers/{class,component,sequence}` contains the FlatBuffers
  schemas and serializer crates that produce `.fbs.bin` outputs.

Omitted and explicitly empty call or template argument lists share an empty
`Listed` value; malformed lists use `Malformed`. The raw label preserves spelling.

For the detailed design and users Guide, see `docs/README.md` in the source tree.

Authoring guides:

- [Element identifiers](https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/element-identifiers.md) — how to link component, class and sequence diagrams
- [Class diagrams](https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/class-diagram.md) — syntax and free-function conventions
- [Sequence diagrams](https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/sequence-diagram.md) — supported syntax and semantics

Class, namespace, package, and global type aliases support C++-style headers such as
`template <typename T, class Traits = std::char_traits<T>> using Text = BasicText<T, Traits>`.
Alias headers support type parameters and defaults, not non-type or template-template parameters.
