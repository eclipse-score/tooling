<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

- ✅ Centralized logic without Bazel module extensions

---

## Directory Structure

```bash
├── BUILD.bazel
├── macros.bzl
└── README.md
```

---

## Key Files

### `macros.bzl`

Defines the main macro to use in projects:

```python
def use_format_targets(fix_name = "format.fix", check_name = "format.check", languages = None):
    ...
```

This sets up:

- `format.fix` — a multi-run rule that applies formatting tools
- `format.check` — a test rule that checks formatting

The `languages` parameter selects which formatters are wired up. Supported values:

| Language   | Formatter                                              |
| ---------- | ------------------------------------------------------ |
| `python`   | `@aspect_rules_lint//format:ruff`                      |
| `rust`     | `@score_tooling//third_party/format:rustfmt_with_policies` |
| `starlark` | `@buildifier_prebuilt//:buildifier`                    |
| `yaml`     | `@aspect_rules_lint//format:yamlfmt`                   |
| `cpp`      | `@llvm_toolchain//:clang-format`                       |

When `languages` is omitted, every language except `cpp` is enabled. C++ is
opt-in so that projects without C++ code do not depend on the LLVM toolchain.

### `MODULE.bazel`

Declares this module and includes required dependencies:

```python
module(name = "score_tooling", version = "2.0.2")
```

---

## Usage

### 1️⃣ Declare the dependency in your project’s `MODULE.bazel`:


### 2️⃣ In your project’s `BUILD.bazel`:

```python
load("@score_tooling//third_party/format:macros.bzl", "use_format_targets")

use_format_targets()
```

This will register two Bazel targets:

- `bazel run //:format.fix` — fixes format issues
- `bazel test //:format.check` — fails on unformatted files

When `starlark` is enabled, two buildifier lint targets are registered as well.
`format.check` only verifies formatting; it does not report buildifier lint
warnings (e.g. `unused-variable`, `native-*`, `module-docstring`):

- `bazel run //:buildifier_lint.fix` — applies formatting and auto-fixable lint warnings
- `bazel test //:buildifier_lint.check` — fails on lint warnings and unformatted files

Run both `//:format.check` and `//:buildifier_lint.check` in CI to enforce
formatting and Starlark lint findings.

Their names can be changed with `starlark_lint_fix_name` and
`starlark_lint_check_name`.

To control which formatters run, pass an explicit `languages` list:

```python
# Only check Python and Starlark.
use_format_targets(languages = ["python", "starlark"])
```

### 3️⃣ In VS Code settings:

⚠️ First formatting run can be slow!

Add the following entry to `.vscode/settings.json`:

```json
"rust-analyzer.rustfmt.overrideCommand": [
    "${workspaceFolder}/.vscode/rustfmt.sh"
]
```

Add `.vscode/rustfmt.sh` file with `+x` permissions:

```bash
#!/usr/bin/env bash

bazel run @score_tooling//third_party/format:rustfmt_with_policies
```

---

## Rust support

- Default formatter label: `@score_tooling//third_party/format:rustfmt_with_policies`, which wraps the
  upstream `rustfmt` binary with the shared `rustfmt.toml` policies from `score_rust_policies`.

---

## C++ support

C++ formatting is opt-in. Enable it by adding `cpp` to the `languages` list:
For this to work you have to have the llvm toolchain in your repository

```python
use_format_targets(languages = ["python", "rust", "starlark", "yaml", "cpp"])
```

- Formatter label: `@llvm_toolchain//:clang-format`, which requires the LLVM
  toolchain (`toolchains_llvm`) to be available in the consuming module.
- clang-format runs with `--style=file`, so a `.clang-format` configuration file
  is expected in the repository tree.
- Because enabling `cpp` introduces the LLVM dependency, it is excluded from the
  default language set.

---

## Benefits

✅ Centralized formatting config with local file scope
✅ Consistent developer experience across repositories
✅ Easily pluggable in CI pipelines or Git pre-commit hooks

---
