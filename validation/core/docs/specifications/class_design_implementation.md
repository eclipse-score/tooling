<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Class Design Implementation Specification

For tested examples, see the {doc}`C++ modelling guide </user_guide/unit_design/class_diagrams>`.

## Purpose

This validator enforces consistency between the class model in the unit design
and the class model extracted from the implementation.

It shall make sure that every class and free function, as well as every class
member, method, enum literal, type alias, and relationship modeled in the unit
design, exists in the implementation and is compatible with it.

Implementation-only entities and members are allowed. The unit design is the
validated contract.

## What is Validated

The validator compares unit design class diagrams with implementation class
diagrams produced by the C++ parser. It receives two indexed class-diagram
inputs:

| Input | Source | Meaning |
|---|---|---|
| `design_classes` | `unit_design` class diagram FlatBuffers | Required class model from the unit design |
| `implementation_classes` | C++ parser class diagram FlatBuffers from `unit` implementation targets | Observed class model from implementation code |

### Entity Presence and Type Consistency

Every entity in the unit design class diagram must have a corresponding entity
in the implementation class diagram. Matching entities must have the same entity
type.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationEntityConsistency`)*

This item covers entity matching and entity type only. The consistency of data
contained by a matched entity is covered by the following type alias, variable,
method, enum literal, relationship, and template parameter items.

If the same class ID is declared more than once across the unit design's input
class diagrams (e.g. an overview and a detail `.puml` file), the declarations
merge: members, type aliases and relationships of all declarations are united,
and a member redeclared identically is kept once. Methods are the same member
when name, parameter types and `const` agree, so `data()` and `data() const`
are two overloads; type spellings are compared normalized, as in the
design-to-implementation comparison. A member redeclared with a different
definition, and a different entity type, stereotype, template parameter list
(one that only adds inferred parameter packs is the same) or enum literal list
(declare all literals in one diagram), are failures naming both conflicting
source locations. The id alone identifies a class, so declarations under
different spellings or aliases merge, as do specializations of one template,
whose ids share the base name. Ids differing only in case are reported as a
duplicate class. A member merged from another diagram is reported at its own
source location.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationDeclarationMerge`)*

### Template Parameter Consistency

Template parameters modeled on unit design entities and methods must match the
template parameters on the corresponding implementation entities and methods.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationTemplateParameterConsistency`)*

For classes, methods, and free functions:

- A nonempty design declaration parameter list may omit trailing implementation
  parameters; omitted entries do not require defaults. Extra design entries and
  skipped intermediate positions are not allowed.
- Explicit parameters match by position, kind, and pack marker; non-type types
  follow **Type Normalization**. Template-template lists follow these rules
  recursively.
- A modeled type-parameter default requires a matching implementation default
  under **Type Normalization**. An omitted design default is unconstrained.
- Omitted design names are unconstrained; explicit names must match. An absent
  (`None`) list matches only `None`, and an explicit empty list only an explicit
  empty list; neither is a wildcard.
- Method/free-function template declarations are checked after selection under
  **Overload Group Matching**.

**Specialization exception:** implementation partial and explicit full
specializations are matched by fully qualified base name only. Their class
template parameters and specialization arguments are not validated against the
design. This exception does not apply to method template parameters. A debug
diagnostic explains when the class template-parameter check is skipped.

When matching partial or explicit full specializations exist, a matching primary
template is included in implementation consistency checks only if its template
parameters match the design. This allows rejection-only primary templates to be
excluded from a specialization's interface contract; the validator does not
determine whether a primary template serves that purpose. Without matching
specializations, the primary template is checked normally, including
template-parameter mismatches. Ordinary non-template classes are not subject to
this primary-template filtering rule.

**Notation:** type, non-type, and template-template parameters support optional
names and packs: `typename... Ts`, `int... Ns`, and
`template<typename> class... Cs`. `class` and `typename` are interchangeable for
type parameters and template-template parameter tails. Packs precede explicit
names (`typename Ts...` is unsupported). Legacy `T` and `Ts...` denote type
parameters; unnamed non-type parameters require built-in or unambiguous compound
types such as `int`, `std::size_t`, or `int*`.

Explicit type parameters support defaults, for example
`+ Find<typename T = int>() : void`. C++ extraction preserves type defaults on
class, method, free-function, and alias templates.

**Scope:** this is a modeling subset, not C++ declaration validation. Defaults on
packs, non-type parameters, and template-template tails, constraints, and complex
declarators are unsupported; type lookup and semantic validity remain the C++
compiler's responsibility. An unsupported template list in a quoted name produces
no template parameter metadata.

### Specialization Interface Matching

A quoted class name may describe a partial or explicit full specialization. Its trailing
template arguments are removed from the design entity ID; an alias does not
change that ID.

The declared interface is checked against **every implementation partial or explicit full
specialization with the same fully qualified base name**, without comparing its
class template parameters or specialization arguments. On the implementation side,
that base name is the qualified ID after removing only its final template-argument
list: `Outer<Policy>::Box<int>` matches `Outer<Policy>::Box`, not `Outer::Box`.
The raw design `<…>` text is not retained for argument comparison, so a typo such as
`<ReturnTyp(ArgTypes...), Capacity, Alignment>` or an unrelated list such as
`<int, X>` does not cause a specialization-argument mismatch. A debug diagnostic
identifies each skipped class template-parameter check and explains this
base-name-only matching limitation.

The design therefore defines one shared contract,
not separate contracts per specialization. Multiple patterns resolve to the
same ID and follow the declaration-merge rules above; conflicting declarations
fail before implementation comparison.

For example, a design entity `Box` is checked against both `Box<int>` and
`Box<double>` explicit full specializations. A design label `Box<int>` still
resolves to the base ID `Box`; it does not select only the `int` specialization.
Each specialization must satisfy the shared member and method contract, including
method template parameters. No template-argument substitution is performed when
comparing member or method types.

Explicit instantiation definitions (`template class Box<double>;`) and declarations
(`extern template class Box<float>;`) reuse an existing template implementation;
they do not define independent interfaces. The C++ extractor excludes these
declarations and their member traversal from the implementation class model.
Their concrete type names remain available when referenced by other declarations.
Implicit uses likewise do not introduce independent interface contracts.

For template-associated class cursors, the extractor distinguishes `template <>`
specialization headers from explicit instantiation headers using declaration tokens,
ignoring comments. An unrecognized header (for example an unsupported macro
expansion) produces a warning and is not collected; it is never silently classified
as a non-template class or an explicit specialization. Such warnings indicate an
incomplete extracted model and must be investigated before relying on validation.

### Type Alias Rules

Both entity-scoped and namespace-scoped type aliases use the same alias
definition comparison rules.

An alias definition matches when both of the following hold:

- Template parameters match under **Template Parameter Consistency**.
- Original type matches under **Type Normalization**.

#### Type Alias Consistency

Every type alias modeled in a unit design entity must exist in the matching
implementation entity under the same alias name, and its alias definition must
match under **Type Alias Rules**.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationTypeAliasConsistency`)*

#### Namespace Type Alias Consistency

Every namespace type alias (`using` at namespace/global scope) modeled in the
unit design must be consistent across design inputs and compatible with the
implementation.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationTypeAliasConsistency`)*

Matching key is `(enclosing namespace, alias name)` where:

- The enclosing namespace is normalized for separators (`.` and `::`) but keeps
  segment spelling and case.
- The alias name is compared exactly.
- Namespace matching is case-sensitive (`Foo::Alias` and `foo::Alias` are
  different declarations).

Validation order for each design key:

1. **Design self-consistency first**: if the same key is re-declared in design
  with different alias definitions under **Type Alias Rules**,
   validation fails with a design conflict diagnostic naming both design
   locations.
2. **Conflict short-circuit**: once a design key is conflicted, implementation
   comparison for that key is skipped to avoid reporting derived mismatches.
3. **Implementation comparison** (non-conflicted keys only):
   - Exact key exists: alias definitions must match under **Type Alias Rules**.
   - Exact key missing, same alias name exists under another namespace:
     report a namespace mismatch (not a missing alias).
   - No same-name candidate exists: report missing namespace alias.

```text
' design overview
namespace score::memory::shared {
  using UserId = std::uint32_t
}
```

```text
' design detail (conflict)
namespace score::memory::shared {
  using UserId = std::uint64_t
}
```

```cpp
// implementation C++ code
namespace score::memory::shared {
using UserId = std::uint32_t;
}
```

The example fails as a **design conflict** even though implementation provides
one declaration, because design declares the same namespace alias key with
incompatible definitions.

### Variable Consistency

Every variable modeled in the unit design entity must exist in the matching
implementation entity. The variable name, normalized data type, visibility, and
static flag must match.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationVariableConsistency`)*

### Method Consistency

Every method modeled in the unit design entity must exist in the matching
implementation entity. The method name, visibility, parameters, and method
modifiers must match, and the normalized return type must also match (this
applies to constructors and destructors too, which typically have no return
type on either side). Method modifiers include `const`, `static`, `virtual`,
`abstract`, `override`, constructor, destructor, and `noexcept`. A nonempty
design parameter list constrains a positional prefix: names, normalized types
(see **Type Normalization**), and variadic/pack-expansion (`...`) markers must
match. Only trailing implementation parameters may be omitted, without requiring
or inspecting defaults; extra design entries, skipped positions, and reordering
are not allowed. An empty list strictly requires zero implementation parameters.
Top-level `const` on a parameter is ignored; see
[Top-level `const` on parameters](#top-level-const-on-parameters).
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationMethodConsistency`)*

`static`, `abstract`, `virtual`, and `override` may each be written either as a
brace qualifier (e.g. `{virtual}`) or as a stereotype (e.g. `<<virtual>>`); both
forms are equivalent. `override` may additionally be written as a bare trailing
keyword after the method signature, mirroring C++ syntax, e.g. `+ Run() override`.
`noexcept` is only written as a bare trailing keyword, e.g. `+ Run() noexcept`.
An `abstract` or `override` method is implicitly `virtual` (matching C++
semantics), so the effective modifier set includes `virtual` even if it was not
written explicitly. The visibility classifier (`+`/`-`/`#`/`~`) is always
written first, before any brace/stereotype modifier, e.g. `+ {virtual} Run()`.

Method `const` qualification may be written as a bare trailing qualifier, e.g.
`+ Empty() const : bool`, or as a stereotype before or after the return type,
e.g. `+ Empty() <<const>> : bool` or `+ Empty() : bool <<const>>`.
These forms are equivalent and can be combined with `noexcept`, e.g.
`+ Empty() const noexcept : bool`. Method qualification is independent of
`const` in a parameter or return type: `+ Value() : const int&` alone does not
declare a const-qualified method.

The trailing-parameter omission rule applies equally to const-qualified and
non-const methods; see the examples under **Overload Group Matching**.

C-style variadic parameters (e.g. `void Log(const char* fmt, ...)`) are not
currently supported by the PlantUML parser and are not validated: a design
parameter is always treated as non-variadic.

Method lookup follows **Overload Group Matching**, including method `const`
qualification when forming candidates. Thus `Check()` and `Check() const` are
distinct overloads, even when their return types are identical. A `const` mismatch is
rejected in both directions: the design is const-qualified but the implementation
is not, or the implementation is const-qualified but the design is not. For a
unique same-named candidate, this produces a method-modifier mismatch showing
`[Const]` versus `[]`. With no compatible candidate, one same-name implementation
yields field-level diagnostics (including parameter count errors); otherwise, a
missing-signature diagnostic is reported.

### Enum Literal Consistency

Every enum literal modeled in the unit design enum must exist in the matching
implementation enum. The full literal data must match.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationEnumLiteralConsistency`)*

### Relationship Consistency

Every relationship modeled on a unit design entity must exist on the matching
implementation entity. Source, target, and relationship type must match.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationRelationshipConsistency`)*

### Free Function Consistency

Every free function (at global or namespace scope) modeled in the unit design
must exist in the implementation. Functions are grouped by fully
namespace-qualified name and follow **Method Consistency** parameter and
no-candidate diagnostic rules and **Overload Group Matching**. Return types and
template declarations must also match; class-only visibility/modifiers do not apply.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationFreeFunctionConsistency`)*

### Overload Group Matching

For each same-name method group within a matched class, or fully qualified free
function group:

1. Form candidates using positional normalized parameter types, counts, and
  variadic/pack flags under **Method Consistency**. For methods, `const`
  qualification must also be equal. For each design declaration, prefer exact
  normalized parameter-type candidates; use structural suffix candidates only
  when no exact candidate exists. Exact matching still permits trailing omission.
2. Require an **injective assignment** covering every design declaration:
   each selects a different implementation; implementation-only overloads may
   remain unused.
3. Check parameter names, return types, template declarations, and applicable
  visibility/remaining modifiers. When parameter-compatible assignments are
  ambiguous, allow exact-match rows to select different implementations. Each
  suffix-fallback row must select the same implementation in every field-consistent
  injective assignment covering the group.

Exact candidates are not replaced by suffix alternatives when field checks fail.
There is no implicit conversion, template deduction, or substitution.

| Design declarations | Implementation overloads | Result |
|---|---|---|
| `f(int)` | `f(int, int)` | Unique trailing omission, no defaults required |
| `f(int)` | `f(int)`, `f(int, int)` | Exact-candidate ambiguity is allowed if either satisfies all field checks |
| `f(Payload&)` | `f(left::Payload&)`, `f(right::Payload&)` | Fail if both satisfy all field checks: suffix assignment is ambiguous |
| `f(Payload&)` | `f(Payload&)`, `f(ns::Payload&)` | Use only the exact candidate, even if the suffix alternative also satisfies all field checks |
| `f(Payload&)`, `f(int)` | `f(ns::Payload&)`, `f(int)`, `f(int, bool)` | Pass if fields match: the suffix row is unique despite exact-row ambiguity |
| `f(int)`, `f(int, int)` | `f(int)`, `f(int, int)` | Unique group-wide assignment |
| `f(int)`, `f(int, int)` | `f(int, int)` | Collision: no injective assignment |
| `f(int)`, `f(int, int)` | `f(int)`, `f(int, int)`, `f(int, int, float)` | Exact candidates only: pass if any one-to-one assignment satisfies all field checks |
| `f()` | `f()`, `f(int)` | Unique zero-parameter candidate |
| `f()` | `f(int)` | Parameter-count mismatch, not omission |
| `f(int)` | `f(double, int)` | Type mismatch, no conversion |
| `f(int id) const` | `f(int id, bool enabled) const` | Unique trailing omission also applies to const-qualified methods |
| `f() const` | `f(int id, bool enabled) const` | Parameter-count mismatch: an empty design list requires zero implementation parameters |
| `f(bool enabled) const` | `f(int id, bool enabled) const` | Type mismatch: the design must specify a positional prefix, not skip the first parameter |
| `f(int id)` | `f(int id, bool enabled) const` | Method const-qualification mismatch: non-const and const methods do not match |
| `template<typename T> f(int)` | `template<typename T> f(int)` | Unique assignment; template declaration matches |
| `template<typename T> f(int)` | `template<typename T, typename U> f(int)` | Unique assignment; trailing template parameter omission is allowed, no defaults required |
| `template<typename T> f(int)` | `template<int N> f(int)` | Unique assignment, then template parameter kind mismatch |
| `template<typename T> f(int)` | `f(int)` | Unique assignment, then template declaration mismatch |
| `template<typename T> f(int)` | `f(int)`, `template<typename T> f(int)` | Pass using the matching template declaration, provided other fields match |
| `template<typename T> f(T)` | `template<typename U> f(U)` | Parameter type mismatch; no template parameter renaming or substitution |
| `template<int N> C` | `template<int N, typename T> C` | Unique trailing omission also applies to non-type parameters |
| `template<int N> C` | `template<typename T, int N> C` | Kind mismatch: the design must specify a positional prefix, not skip the first parameter |
| `template<int N> C` | `template<long N> C` | Non-type parameter type mismatch; no conversion |
| `template<int N> C` | `template<int M> C` | Explicit non-type parameter names must match |
| `template<std::size_t N> C` | `template<size_t N> C` | Non-type parameter types match after type normalization |
| `template<template<typename> class C> Owner` | `template<template<typename> class C, typename T> Owner` | Unique trailing omission also applies to template-template parameters |
| `template<template<typename> class C> Owner` | `template<template<typename U> class C> Owner` | Inner template-template lists also allow trailing omission |
| `template<template<typename T> class C> Owner` | `template<template<int N> class C> Owner` | Nested template parameter kind mismatch |
| `template<template<typename> class C> Owner` | `template<typename C> Owner` | Template-template and type parameters do not match |

The `template<...> f(...)` notation above describes declaration metadata, not
template call arguments; return types and parameter names are omitted for brevity.
A unique parameter-compatible assignment can still fail subsequent field checks.
Multiple field-consistent assignments pass unless a suffix-fallback row can select
different implementations across them. No field-consistent assignment still fails.

Field-consistency and collision diagnostics include the design and implementation
declarations, recorded parameter spellings/flags, and source locations.
No-candidate diagnostics follow **Method Consistency**.

Grouping ignores source location. Methods and free functions normalize spelling
for grouping and merge duplicate records
whose non-location fields are fully equal after normalization.
Distinct conflicting records remain. This is not
full C++ redeclaration resolution. Member `const` qualification distinguishes
candidates; ref qualification is not represented or checked.

#### Effect of Partial and Explicit Full Specializations

Class specialization matching and overload matching operate at different levels.
Under **Specialization Interface Matching**, every implementation partial or
explicit full class specialization with the same fully qualified base name is
checked against the shared design contract. Overload assignment is performed
**separately within each matched implementation class**, not across a combined
pool of methods from all specializations. Two specializations each providing
`f(int)` therefore do not, by themselves, create overload ambiguity.

| Design contract | Implementation specializations | Result |
|---|---|---|
| `Box<T>` with `f(int)` | Partial specialization `Box<T*>` and full specialization `Box<int>`, each with only `f(int)` in that method group | Unique method assignment in each specialization; both are checked |
| `Box<T>` with `f(int)` | `Box<int>` with `f(int)`; `Box<double>` with `f(int)` and `f(int, double)` | Both pass if each specialization has a field-consistent assignment; exact-candidate ambiguity in `Box<double>` is allowed |
| Design label `Box<int>` with `f(int)` | `Box<int>` with `f(int)`; `Box<double>` without `f` | Both specializations are checked by base name; missing method in `Box<double>` fails validation |

In these examples:

- `Box<T>` declares a class template, but `f(int)` requires an `int` parameter,
  not `T`. Even a design label `Box<int>` matches specializations by base name
  `Box`, not by the argument `int`.
- Class specializations skip class template-parameter and specialization-argument
  checks only; their members and method template declarations are still checked.
  A matching primary template is also checked if its template parameters match
  the design (see **Template Parameter Consistency**).
- Methods and free functions follow the overload rules above, with no preference
  for explicit full function specializations. C++ function templates cannot be
  partially specialized; additional function templates are overloads.

### Type Comparison and Normalization

Type comparison follows this order:

1. If the design expression contains a root-qualified name and the implementation
  provides an expression, use structural matching only; normalized text cannot
  bypass the complete-name requirement.
2. Otherwise, compare `TypeDescription.raw_text` using the normalization rules below.
3. If the normalized text does not match and both sides provide
  `TypeDescription.expression`, try structural matching. Unrooted design names
  may match suffixes of implementation names; rooted names must match completely.

Structural matching preserves type structure and is directional, not general
semantic equality. It performs no declaration lookup or alias expansion.
Comparison does not modify extraction-layer `raw_text`.

Before raw-text comparison, the validator applies limited normalization.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationTypeNormalization`)*

| Input form | Normalized form |
|---|---|
| `std::uint8_t` | `uint8_t` |
| `uint8_t *` | `uint8_t*` |
| `Payload &` | `Payload&` |
| `uint8_t* const` | `uint8_t*const` |
| `vehicle.Engine` | `vehicle::Engine` |

The last row accounts for a difference between the class diagram and
implementation parser UIDs: dots used as namespace separators are converted to
`::` before comparison. This applies to type names, class/entity IDs, and
relationship source/target identifiers alike. For full-string comparisons,
cv-qualifiers such as `const`
and `volatile`, and the pointer/reference decorators `*`/`&`, are preserved
(only the spacing around them is normalized). The `uint8_t* const` row
accounts for the implementation parser printing a const pointer as
`uint8_t *const`, which is compared against the design form `uint8_t* const`.
Structural type expressions preserve the same outer cv/pointer/reference structure.

Matching an unqualified implementation type against its fully qualified design
spelling (`CommandResult` inside namespace `ns` against `ns::CommandResult`) is
not supported yet; the types are compared as written.

(top-level-const-on-parameters)=
#### Top-level `const` on parameters

Top-level `const` on a by-value parameter is not part of the C++ signature, so
it is ignored when comparing method and free function parameter types. Low-level
`const` is part of the type and must match.
*(Requirement: {requirement:downstream-ref}`Tools.ClassDesignImplementationTopLevelConstParameters`)*

| Design parameter type | Implementation parameter type | Result |
|---|---|---|
| `const int` | `int` | match |
| `int* const` | `int*` | match |
| `const Box<int*>` | `Box<int*>` | match |
| `const int*` | `int*` | mismatch |
| `const int&` | `int&` | mismatch |

In full-string comparisons, top-level `const` is not ignored for return types,
variable data types, or type alias original types; those are compared as written.
`volatile` is not supported by this parameter-normalization rule. When both types
have expression trees, the same parameter-normalization rule applies.

The class diagram reader already rewrites `::` to `.` in class/entity IDs,
enclosing namespace IDs, and relationship endpoints of both inputs, so
sequence validators and this validator compare IDs in the same form. Type
names are read as written and normalized only here.

Parameter candidates prefer normalized signatures, then structured name-suffix
matching; each fallback row's selected implementation must be unique across
field-consistent group assignments. Return,
variable and alias target types also support suffix matching, preserving type
structure. No declaration lookup or alias expansion is performed.
An implementation declared with `Alias` does not match a design using its
target type, even when both refer to the same C++ type.
Root-qualified design type names (`.T` or `::T`) must match the complete
implementation name, not a suffix. Diagnostics preserve their root markers,
including inside template arguments.
When implementation type structure is missing, comparison falls back to existing
text normalization: `::Payload` matches `Payload`, but `Box<::Payload*>` does not
match `Box<Payload*>`; root markers inside template arguments are not removed.

Diagnostics distinguish ambiguous suffix assignments from assignments with no
field-consistent solution.

#### TypeDescription expression comparison

Each `TypeDescription` provides a raw type spelling and may provide an expression
tree. Complete normalized spellings are checked first, except rooted design
names require structural validation when both trees exist. Structural fallback
allows a **nonempty design prefix to omit trailing outermost template arguments**;
explicit arguments must match in order. Defaults are neither required nor inferred.
If either tree is absent, only complete spelling comparison applies.

For example, first define a custom C++ template and use it as a
method parameter type:

```cpp
template<typename First, typename Second, typename Third>
struct Envelope {};

struct Consumer {
  void Accept(Envelope<int, float, double> input);
};
```

The design may describe only the first two template arguments:

```plantuml
struct Consumer {
  + Accept(input: Envelope<int, float>) : void
}
```

`Accept` still has one function parameter, `input`. Its type constrains `int` and
`float` and omits `double`. This is validation shorthand, not valid C++ usage of
`Envelope<int, float>` with the definition above.

| Design type | Implementation type | Result |
|---|---|---|
| `Envelope<int>` | `Envelope<int, float, double>` | Match: two trailing arguments omitted |
| `Envelope<int, float>` | `Envelope<int, float, double>` | Match: one trailing argument omitted |
| `Envelope<float>` | `Envelope<int, float, double>` | Mismatch: first argument differs |
| `Envelope<int, double>` | `Envelope<int, float, double>` | Mismatch: an intermediate argument cannot be skipped |

Names follow the directional suffix and rooted-name rules above. Qualifiers and
indirection must match at each layer; cv order within a layer is canonicalized.
Only parameter by-value and pointer top-level `const` are ignored. Returns,
fields and aliases retain all cv. For example, `Envelope<int>&` matches
`Envelope<int, float>&`, and `Outer<Envelope<int>>` matches
`Outer<Envelope<int>, double>`.

**Unsupported relaxations**

| Scenario | Restriction or example |
|---|---|
| Omission inside internal types | These pairs do not match: `Outer<Envelope<int>>` vs `Outer<Envelope<int, float>, double>`; `Envelope<int>[3]` vs `Envelope<int, float>[3]`; `void (*)(Envelope<int>)` vs `void (*)(Envelope<int, float>)`; `Outer<int>::Inner<float>` vs `Outer<int, double>::Inner<float>`. Function return types follow the same restriction. |
| Type structure changes | Bare `Envelope<int>` does not match `const Envelope<int, float>&`; `&` vs `*` and `&` vs `&&` do not match. `Envelope<const int>` does not match `Envelope<int, float>`; `const K&` does not match `K&`. |
| Missing or excessive design arguments | `Envelope` and `Envelope<>` are not wildcards; empty lists match only empty lists. Design `Envelope<int, float>` does not match implementation `Envelope<int>`. |
| Either expression tree is missing | Raw spellings `Envelope<int>` and `Envelope<int, float>` do not match; the validator does not parse raw text to recover omitted arguments. |

No alias expansion, default insertion or template-parameter substitution is performed:
with `using Alias = int`, design `int` does not match implementation `Alias`;
`Envelope<int>` is not completed using defaults, and `T` is not replaced with `int`.
Literal-bearing raw spellings require exact equality, so `Tag<"std::x">` does not
match `Tag<"x">`.

The policy applies to alias targets, fields, method/free-function returns and
parameters. Missing types match only missing types. Callable deduplication uses
complete normalized fields and spellings, ignoring source location and expression
storage, not prefix matching. Overload candidates prefer complete normalized
signatures; structural fallback requires a unique implementation across
field-consistent assignments.

## Failure Cases

| Failure case | Validation rule |
|---|---|
| Duplicate class ID across unit design class diagrams | Entity Presence and Type Consistency |
| Missing implementation entity | Entity Presence and Type Consistency |
| Entity type mismatch | Entity Presence and Type Consistency |
| Entity template parameter mismatch | Template Parameter Consistency |
| Missing type alias | Type Alias Consistency |
| Type alias original type mismatch | Type Alias Consistency |
| Conflicting namespace type alias re-declarations in unit design | Namespace Type Alias Consistency |
| Missing namespace type alias | Namespace Type Alias Consistency |
| Namespace of same-name type alias differs between design and implementation | Namespace Type Alias Consistency |
| Namespace type alias template parameters mismatch | Namespace Type Alias Consistency |
| Namespace type alias original type mismatch | Namespace Type Alias Consistency |
| Missing variable | Variable Consistency |
| Variable type, visibility, or static flag mismatch | Variable Consistency |
| Missing method | Method Consistency |
| Method return type, visibility, parameter, or modifier mismatch | Method Consistency |
| Method `const` qualification mismatch in either direction | Method Consistency |
| Method template parameter mismatch | Template Parameter Consistency |
| No field-consistent member/free-function overload assignment | Overload Group Matching |
| Multiple designs contend for too few compatible implementations | Overload Group Matching |
| Incompatible expression structure, strict nested-argument mismatch, or unequal complete types when either expression tree is absent | Type Normalization |
| Missing enum literal | Enum Literal Consistency |
| Enum literal data mismatch | Enum Literal Consistency |
| Missing relationship | Relationship Consistency |
| Relationship source, target, or type mismatch | Relationship Consistency |

## Debug Output

The validator emits debug output containing:

- the design entity ID being compared
- the implementation entity ID being compared
- detailed design entity snapshots at trace level
- detailed implementation entity snapshots at trace level
- type aliases, variables, methods, template parameters, enum literals, and
  relationships for each matched entity

Failure messages contain source file and source line information when available.
Missing or empty source metadata is rendered as `<unknown>`.
