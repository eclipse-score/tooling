<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# libclang function extraction and control flow

This document records the current contract for extracting C++ callable
definitions and their control flow. It describes the assumptions made by
`FunctionVisitor`, rather than the complete libclang API. For the overall
per-source-file analysis flow, see [libclang C++ source analysis](ast-traversal.md).

## Function extraction

A callable becomes a `FunctionDef` only when all of the following hold:

1. it is in an eligible project source or header file;
2. a `FunctionId` can be derived;
3. its cursor kind maps to a supported `FunctionKind`;
4. it owns a direct `CompoundStmt` body.

System and external dependency paths are excluded before function extraction.
Sources of the analyzed target's own repository stay in scope even when it is a
dependency module under `external/<repo>` (`--source-root`).
When a project header definition is visible in multiple translation units, the
parser retains one `FunctionDef`, keyed by its source path and byte offset.

Header definitions are parsed in the context of each translation unit. The
parser does not merge or preserve different preprocessor configurations for
the same header definition. For example:

```cpp
// feature.h
inline int behavior() {
#ifdef FEATURE_ENABLED
  return enabled();
#else
  return disabled();
#endif
}

// a.cpp
#define FEATURE_ENABLED
#include "feature.h"

// b.cpp
#include "feature.h"
```

The `behavior` definition is analyzed once per source location after header
definitions from the translation units have been aggregated. Consequently,
the model cannot represent both preprocessor variants, or guarantee which
configuration's body and call relationships are retained. Supporting this
requires configuration-aware extraction rather than source-location-only
deduplication.

A declaration-only function therefore does not produce a `FunctionDef`. This
is important because an empty function body and the absence of any function
body have different meanings.

The function visitor first derives the function identity. Subsequent diagnostic
messages can then include a qualified name rather than only an unqualified
cursor spelling.

### Function body processing

A function cursor's direct children include parameter declarations and, for a
normal definition, a `CompoundStmt`. The visitor locates that `CompoundStmt`
and passes it to the compound-statement processor.

The compound statement processor processes direct statements in source order:

- `IfStmt` is represented as one `BodyItem::Branch` with ordered cases. A case
  has an optional `GuardExpression`, a body, and a source location; a final
  `else` case has no guard. When libclang exposes supported unary and binary
  cursor layouts, a guard preserves `&&`, `||`, and `!` as a tree so condition
  calls retain their C++ short-circuit execution prerequisites. Other
  expressions remain source-backed opaque leaves. An `else if` chain is
  flattened into additional cases. Unsupported `IfStmt` child layouts use a
  conservative fallback that preserves reachable calls without inventing an
  unreliable branch shape;
- `ForStmt`, `WhileStmt`, and `DoStmt` are represented as `BodyItem::Loop`
  with a typed `LoopKind`;
- `CallExpr` is represented as `BodyItem::Call` when its target has a different
  owner;
- Structured modeling for `switch` and `try/catch` is TBD. Until dedicated
  body-item representations are added, calls nested in these constructs are
  traversed conservatively, but their original control-flow shape is not
  preserved;
- other non-control-flow statements are searched recursively for calls.

Calls nested within another call are emitted before their enclosing call. This
is structural nesting order only. The visitor does not claim an evaluation
order between sibling C++ call arguments.

### Current limitations

The callable model currently represents calls only when the callee has a
different scope from the caller. Calls between functions in the same scope are
therefore not emitted as `BodyItem::Call` entries. This is intentional for the
current cross-owner relationship model, but it means the extracted body is not
a complete call graph.

Loop extraction currently represents the loop body and does not separately
model calls in a loop initializer, condition, increment expression, or range
expression.

For `IfStmt`, the structured representation requires libclang to expose the
expected direct-child layout. An initializer form such as C++17's `if`
statement with an initializer can use the fallback path: reachable calls are
retained, but the initializer and condition are not represented as a reliable
branch shape.

### Parameter and return types under unresolved includes

When a `#include` fails to resolve, clang recovers by silently replacing the
affected type with a placeholder (typically `int`) so it can keep parsing. The
visitor detects this via the declaration's (or its enclosing callable's)
invalid-declaration state and falls back to re-tokenizing the source to
recover the type as written, but only when that recovered spelling actually
differs from clang's reported type -- so a declaration that is valid despite
an invalid sibling (e.g. a method whose return type is fine but whose
parameter type failed to resolve) keeps its real, clang-resolved type rather
than being overridden. The recovery also handles operator overloads,
out-of-line definitions, and nested templates; see
`cpp/libclang/integration_test/cases/unresolved_type_edge_cases` for worked
examples, and the one known limitation: an unnamed parameter whose type is
itself entirely unresolved has no libclang source range to recover from, so
clang's placeholder is reported as-is in that case.

## Callable scope and identity

A `FunctionId` contains a callable name and a structured `Scope`.

```text
FunctionId = Scope + function name
```

`Scope` distinguishes:

- `Global` for global functions;
- `Namespace(path)` for namespace functions;
- `Type { namespace, type_path }` for member functions.

Keeping the scope structured prevents a namespace and a type with the same
spelling from being treated as the same owner. It also preserves nested types.
For example:

```cpp
namespace app {
class Outer {
public:
    class Inner {
    public:
        void run();
    };
};
}
```

is represented conceptually as:

```text
Scope::Type {
    namespace: ["app"],
    type_path: ["Outer", "Inner"],
}
FunctionId: app::Outer::Inner::run
```

The scope adapter extracts this information from semantic parents. It keeps
namespace paths distinct from type paths because they have different C++
semantics.

### Overloads

The current `FunctionId` does not include parameter types. Consequently,
overloads in the same scope currently share an identity for call-resolution
purposes. Do not use `FunctionId` as a single-value de-duplication key until a
signature is added to the model.

For example:

```cpp
void process(int);
void process(double);

void run() {
  process(1);
}
```

Both overloads currently have the same conceptual identity: global scope plus
the name `process`. As a result, a call such as `process(1)` cannot be reliably
associated with the `int` overload by `FunctionId` alone. Parameter types, and
possibly additional overload-resolution information, must be part of the
callable identity or call-resolution model to support this case.

## Supported cursor kinds

The top-level visitor currently dispatches these cursor kinds to
`FunctionVisitor`:

| libclang cursor kind | Function kind |
| --- | --- |
| `FunctionDecl` | `Free` |
| `FunctionTemplate` | `Free` at global or namespace scope; `Method` or `StaticMethod` at type scope |
| `Method` | `Method` or `StaticMethod` |
| `Constructor` | `Constructor` |
| `Destructor` | `Destructor` |

C++ member operator overloads such as `operator+` and `operator[]` are normally
reported as `Method`; the current model does not use a distinct operator-method
kind.

`FunctionVisitor` has internal kind mappings for `Constructor`, `Destructor`,
and `ConversionFunction`. The top-level visitor currently dispatches
constructors and destructors for extraction, but still logs and ignores
`ConversionFunction`. A conversion operator such as `operator bool()` is a
`ConversionFunction` and is distinct from a normal operator overload.

Namespace-level function templates are extracted as `FunctionDef` entries with
`Free` kind. Member function templates are classified as `Method` or
`StaticMethod` according to their type scope and static modifier. Their compound
bodies and call relationships are processed in the same way as non-template
functions. Class visitor handling of method templates remains independent from
extraction of function bodies and call relationships.
