<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Class Diagram Support Guide

This guide describes class-diagram syntax that has specific semantic meaning in
the PlantUML parser and resolver.

## Callback interfaces

In architectural public API diagrams, model a named callable as an interface
stereotyped `<<callback>>`. Its public `operator()` declaration records the
callable signature; API methods can then refer to that interface in their
parameter types:

```plantuml
@startuml callbacks
interface MessageCallback <<callback>> {
    +operator()(connection: Connection, message: Message): void
}
interface IServer {
    +StartListening(sent_callback: MessageCallback): void
}
@enduml
```

The stereotype is only valid on an interface with exactly one public `operator()` that some public
API method takes as a parameter, and a parameter type shall name exactly one callback interface
(qualify it when same-named callbacks exist in several namespaces); the public API validators
report anything else. The sequence
checks are described in
[`sequence_public_api.md`](../../../validation/core/docs/specifications/sequence_public_api.md).

## Const-qualified methods

Method `const` qualification may be written as a bare qualifier after the
parameter list or as a `<<const>>` stereotype before or after the return type.
The following declarations are equivalent and may be combined with `noexcept`:

```text
+ Empty() const noexcept : bool
+ Empty() <<const>> noexcept : bool
+ Empty() : bool <<const>> noexcept
```

Each describes the C++ declaration `bool Empty() const noexcept;`. Choose one
form per method; these alternatives are not separate overloads.

Method qualification is independent of `const` in a parameter or return type.
For example, `+ Value() : const int&` declares a non-const method returning a
reference to const data. To qualify the method as well, write
`+ Value() const : const int&` or `+ Value() : const int& <<const>>`.

Const and non-const methods with the same name and parameter types are distinct
overloads. The parser preserves their method qualifiers, independently of
their return types:

```plantuml
@startuml const_overloads
class Engine {
    + Value() : int&
    + Value() const : const int&
}
@enduml
```

## Const pointers in types

A `const` that follows `*` is part of the type, not a method qualifier. It is
accepted in return types, parameter types, attributes, and type aliases:

```text
+ Get() : const int* const
+ Release(p: void* const, count: const int) : void
- buffer_ : int* const
+ using Handle = int* const
```

A bare `const` after the return type is not accepted; write the method
qualifier after the parameter list or use `<<const>>`. East-const spelling
(`int const`) is not supported; write `const int`.

## Type aliases

Class, namespace, package, and global scopes accept `using Alias = Type` with an optional semicolon.
Package aliases use the package's qualified name as their enclosing namespace.
Type expressions support `typename T::type` and template owners followed by member
types, including nested template arguments and the `::template` disambiguator:

```text
template <typename K, typename V, typename Comp = std::less<K>> using Map = std::map<K, V, Comp>
template <class T> using Element = typename T::type
template <class T> using Rebound = typename T::template rebind<int>::type
using Vector = std::vector<T>
```

Alias templates support named `typename` / `class` type parameters, type defaults,
and type-parameter packs without defaults. Non-type parameters, template-template
parameters, and empty template headers are not supported. Declare parameters in
`template <...>`, not after the alias name: use `using Map = ...`, not
`using Map<K, V> = ...`.

The parser preserves the declared type text. It does not expand aliases,
substitute default arguments, or deduce dependent types such as `T::type`.

## Free functions

Use an `entity` with the `<<function>>` stereotype to group free functions.
The entity is a syntactic container only and is omitted from the resolved
class-diagram model. Its methods resolve as free functions in the enclosing
namespace.

```plantuml
@startuml algorithms
namespace amp {
    namespace algorithm {
        entity Placeholder <<function>> {
            + clamp(value, min, max)
            + max<T>(a, b)
        }
    }
}
@enduml
```

This resolves to the free functions `amp.algorithm.clamp` and `amp.algorithm.max`.
Visibility markers such as `+` are accepted for PlantUML compatibility and do not
affect free-function semantics.

The parser currently preserves only the entity's name, namespace, package,
stereotypes, and methods. Entity-level template parameters, `extends` and
`implements` clauses, attributes, and `using` type aliases are not represented
in the entity model. The grammar may accept these constructs, but the parser
silently drops them, so do not rely on them. Use method-level template
parameters for templated free functions.

Method and free-function type parameters accept explicit defaults, for example
`+ max<typename T = int>(a, b)`. Defaults are preserved as type spellings,
including nested template types. Packs, non-type parameters, and template-template
parameter tails do not support defaults.

An `entity` without `<<function>>` is not modeled as a class-diagram entity.
Use the corresponding PlantUML declaration (`class`, `interface`, or `struct`)
to model those element kinds. The `entity <<function>>` handling is a focused
extension for grouping free functions, not a general substitute for those
declarations.
