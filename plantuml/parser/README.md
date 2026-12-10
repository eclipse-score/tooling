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
| `--fta-output-dir <DIR>` | Treat all inputs as fault-tree diagrams and write the `RootCause` stub `fta_events.trlc` to this directory; requires `--fta-package` | none (no output) |
| `--fta-package <NAME>` | TRLC package of the generated FTA stub (a TRLC identifier); requires `--fta-output-dir` | none |
| `--fta-check` | Treat all inputs as fault-tree diagrams, validate them strictly and write nothing: a duplicate alias, and a `$RootCause` or `$TransferInGate` not connected to any `$FailureMode`, are errors (all reported together) instead of warnings. Not combinable with `--fta-output-dir`, `--fta-package`, `--fbs-output-dir`, `--api-output-file`, `--source-name`, `--output-stem`, `--include-file` or `--include-source-name` | off |
| `--output-stem <STEM>` | Override the file stem used to name every output file for this run, instead of deriving it from the input file's own basename. Requires exactly one input file. | none (uses the input file's basename) |
| `--include-file <FILE>...` | File that `!include` directives may name besides the diagrams (repeatable; `.puml` or `.iuml`). It is neither parsed as a diagram nor written as an output. Not combinable with `--fta-output-dir`. | none |
| `--include-source-name <PATH>...` | Workspace-relative path embedded in the source locations of each `--include-file`; give none or one per `--include-file`, in the same order. | the file's absolute path |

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

- `tools/metamodel/{class,component,sequence}` contains the logical model types.
- `tools/serialization/flatbuffers/{class,component,sequence}` contains the FlatBuffers
  schemas and serializer crates that produce `.fbs.bin` outputs.

For the detailed design and users Guide, see `docs/README.md` in the source tree.

Authoring guides:

- [Element identifiers](https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/element-identifiers.md) — how to link component, class and sequence diagrams
- [Class diagrams](https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/class-diagram.md) — syntax and free-function conventions
- [Sequence diagrams](https://github.com/eclipse-score/tooling/blob/main/plantuml/parser/docs/sequence-diagram.md) — supported syntax and semantics

Class, namespace, package, and global type aliases support C++-style headers such as
`template <typename T, class Traits = std::char_traits<T>> using Text = BasicText<T, Traits>`.
Alias headers support type parameters and defaults, not non-type or template-template parameters.
