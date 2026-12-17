<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# API Surface Stability Check

Ensures the public C++ API of a library doesn't change accidentally.
Uses **libclang in-process** for robust C++ parsing that
correctly handles preprocessor directives, macros, templates, ifdefs, and
conditional compilation.

## How it works

1. One hermetic Bazel action loads libclang and parses the target headers with
   compiler flags from `cc_toolchain` and includes/defines from CcInfo
2. Python projects native declarations and applies public API policy, producing JSON
3. The extracted API surface is compared against a committed lock file (JSON)
4. If the API has changed, the test fails with a clear diff
5. An implicit `<name>.update` target allows intentional API changes to be committed

Both documented and undocumented public symbols are compared for API changes.
Documentation enforcement is a separate, optional check enabled with `check_docs = True`.

## Adopting it in another repository

1. Depend on `score_tooling` in your `MODULE.bazel`:

```starlark
bazel_dep(name = "score_tooling", version = "<version>")
```

2. Register a hermetic LLVM toolchain (e.g. with `toolchains_llvm`) and make its
   repositories visible to your root module. Use LLVM **19.1.7**, matching the pinned
   Python `clang.cindex` binding. By default the rule uses the
   `cc_toolchain` target `@llvm_toolchain//:cc-clang-x86_64-linux`, which is what
   `toolchains_llvm` generates for `llvm.toolchain(...)` +
   `use_repo(llvm, "llvm_toolchain", "llvm_toolchain_llvm")`.
   `score_tooling` does not provide this repository to consumers (its own LLVM
   toolchain is a dev dependency), so the `cc_toolchain` attribute below can be used
   to point at another repository/target providing a matching clang `cc_toolchain`.
   Also override `libclang` if the shared library is not at
   `@llvm_toolchain_llvm//:lib/libclang.so`.
   The checks are Linux-only (`target_compatible_with = ["@platforms//os:linux"]`).

3. Load the macro in your `BUILD` file (also re-exported from `@score_tooling//:defs.bzl`):

```python
load("@score_tooling//api_surface:api_surface.bzl", "api_surface_test")
```

4. Add the test target (an implicit `<name>.update` target is created automatically):

```python
api_surface_test(
    name = "api_surface_test",
    target = ":your_cc_library",
    check_docs = False,  # Set True to enforce \api documentation
    lock_file = "api_surface.lock.json",
    # cc_toolchain = "@my_llvm//:cc-clang-x86_64-linux",  # optional override
    # libclang = "@my_llvm_distribution//:lib/libclang.so",  # matching LLVM 19
)
```

5. Generate the initial lock file, then commit it:

```bash
bazel run //your/package:api_surface_test.update
```

6. Verify the API surface:

```bash
bazel test //your/package:api_surface_test
```

After an intentional API change, rerun the `.update` target, review the lock file diff
and commit it.

## Rule Attributes

### `api_surface_test`

| Attribute       | Type     | Description                                                  |
|-----------------|----------|--------------------------------------------------------------|
| `target`        | label    | cc_library target whose public headers root the API |
| `lock_file`     | label    | The committed JSON lock file to compare against (in the current package) |
| `check_docs`    | bool     | If true (default), fail when public symbols lack `\api` documentation  |
| `cc_toolchain`  | label    | Hermetic LLVM `cc_toolchain` supplying parser flags. Default: `@llvm_toolchain//:cc-clang-x86_64-linux` (resolved in the calling repository) |
| `libclang`      | label    | Matching LLVM 19 shared library. Default: `@llvm_toolchain_llvm//:lib/libclang.so` (resolved in the calling repository) |
| `target_compatible_with` | list or `select()` | Additional constraints for the generation, test and `.update` targets, on top of the Linux-only constraint. If they are not satisfied, the targets are incompatible and skipped. Default: none |

The C++ standard and all built-in compiler flags (target, sysroot, standard library)
come from this toolchain's `c++-header-parsing` action, so no system clang is needed.
Both the toolchain and libclang use the execution configuration. The shared library,
all toolchain files and transitive headers are action inputs. Types referenced by
the public API are followed into dependency public headers; unrelated declarations
in those headers are excluded.
No host compiler, AST-dump subprocess or intermediate AST file is used. Parse errors
(including missing headers) fail extraction instead of generating a partial lock file.

### Backend and policy

`libclang_backend.py` supplies an in-memory declaration projection to the existing
Python semantic policy in `extract_api.py`. Native cursor types, canonical alias/base
types, access, explicit constructor references, final attributes and raw comments
drive extraction. This keeps alias following, inherited protected/final filtering,
template signatures, ADL friends and documentation partitioning in one policy layer.
The projection is not serialized and there is no alternate JSON-AST backend.

Clang's declaration printer recovers `constexpr`, macro-expanded explicit-specifiers,
linkage blocks and deleted free functions; declaration tokens recover conditional
`explicit(...)` and `extern template` syntax absent from the C API. Quoted tokens are
preserved during explicit-specifier recovery. It is not a C++ parser.
Template classes retain both `template_class` and `class` entries for schema compatibility.
Field signatures include their declared type for both direct and alias-followed fields,
so changing a public field's type is detected.

### Backend validation

Run `bazel test //api_surface/tests/...`. Python end-to-end tests use the direct backend
with the production hermetic toolchain flags. Build-action tests compare all 23 golden
headers, including every documented/undocumented entry and duplicate (order and target
label metadata are not API shape). No golden regeneration is required for backend parity.
The pure-Python binding lock is shared by Python 3.11/3.12; update it with
`bazel run //api_surface:requirements.update` and run `bazel mod deps` after dependency changes.
The package-local generator preserves the copyright/SPDX header during update and drift checking.

### Restricting the check to some build configurations

If the public API depends on the build configuration, e.g. because optional features
add API behind feature flags, its stability may only be guaranteed in some of them.
Use `target_compatible_with` to check the lock file only there:

```python
api_surface_test(
    name = "api_surface_test",
    target = ":your_cc_library",
    lock_file = "api_surface.lock.json",
    target_compatible_with = select({
        ":no_experimental_features": [],
        "//conditions:default": ["@platforms//:incompatible"],
    }),
)
```

In all other configurations the test and its `.update` target are skipped by wildcard
patterns such as `bazel test //...`. Requesting them explicitly is an error, as for any
incompatible target.

## Lock file format

The lock file is a JSON document produced by `extract_api.py` with the target label
(`target`), the documented public symbols (`symbols`) and the public symbols lacking
`\api` documentation (`undocumented_symbols`). Each entry holds `name`,
`qualified_name`, `kind` and `signature`. The comparison uses the union of both lists
(sorted), so a symbol moving between them does not count as an API change; adding
documentation is therefore possible without touching the lock file.

An implicit `<name>.update` runnable target is automatically created alongside every
`api_surface_test`. Run it with `bazel run` to regenerate the lock file after an
intentional API change.

## How Public Symbols Are Identified

The tool tracks:
- `using` / `typedef` declarations
- `class` / `struct` declarations (non-forward)
- Forward-declared / incomplete types (pimpl), as `forward_class`
- `enum` / `enum class` declarations, including underlying integer types and
  effective enumerator values
- Free functions and global variables at namespace scope
- Public **and protected** methods in class bodies and type aliases, including
  members inherited via public bases (protected members use a `protected_` kind
  prefix so public vs protected is distinguishable). Protected members are
  excluded for `final` classes, including protected inherited constructors and
  members followed through aliases; public inherited members remain included
- Member function templates, including constructor templates with their parameter
  types and qualifiers
- Ref-qualified overloads (`void f() &;` vs `void f() &&;`)
- Friend functions with a parameter of the class type (callable via ADL), including
  hidden friends defined in-class and friends declared in a private section, as
  `friend` / `template_friend`. They are qualified with the enclosing namespace
  of the class (e.g. `ns::operator<`), not the class
- Friends and non-member operators of a class re-exported through a `using`
  alias are followed like its members and listed in the alias's namespace
  (`friend`, or `free_operator` for non-member operators declared in an
  internal namespace such as `impl`). Non-member operators in public namespaces
  stay regular `function` entries
- Explicit `extern template` instantiations, as `extern_template`
- Template variants of all the above

The extracted signature also captures API-relevant qualifiers so that changing
them is detected: `constexpr`, `extern` / `extern "C"` linkage, and C++ standard
attributes (`[[nodiscard]]`, `[[deprecated]]`, ...). SFINAE constraints appearing
in a function's return type (e.g. `std::enable_if_t<...>`) are part of the
signature as well.

Symbols in `detail`, `internal`, or `impl` namespaces are automatically excluded.

## Documentation Enforcement

When `check_docs = True`, the tool verifies that every public symbol, friend functions and
operators included, has:
- A `\api` (or `@api`) doxygen marker
- A `\brief` (or `@brief`) description

This ensures the public API is fully documented for end-users.
