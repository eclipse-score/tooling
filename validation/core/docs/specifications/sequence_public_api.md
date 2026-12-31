<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Sequence Public API Specification

## Purpose

This validator enforces consistency between sequence diagrams and the public
API of the SEooC:

- **Sequence diagrams**
- **Public API diagrams**

It runs whenever sequence and public API diagrams are provided. It needs
neither component nor internal API diagrams. The callback declaration checks
only need the public API diagrams.

## What is Validated

All comparisons are case-sensitive.

Only operation calls (synchronous `->` and asynchronous `->>` messages) between
an `actor` and the SEooC are validated. Replies, create and delete messages,
calls to or from `<<external>>` participants and gate messages are not checked.
Method names are extracted as described in `sequence_internal_api.md`.
Repeated identical calls are reported once.

### Public API Boundary

A call from an actor to the SEooC shall use a method declared on a public API
interface the called element provides. A callback, that is a call (synchronous
or asynchronous) from an element of the SEooC to an actor, shall be labelled
with the name of a public API interface the calling element requires, or one of
its methods. Callback-value names are also accepted when they resolve to a
callback parameter declared by the public API or to a callback value registered
earlier in the same sequence diagram.
*(Requirement: {requirement:downstream-ref}`Tools.SequencePublicApiBoundary`)*

The scope of an element comes from the component diagram: it provides a public
interface when bound with `)-` and requires it when bound with `-(`. A
component or SEooC lifeline has the interfaces of the units inside it. When no
component diagram is provided, or the element binds no public interface, the
call is checked against the whole public API by name. A scoped error names the
interfaces that were searched.

An actor call may write the method with its interface as qualifier, such as
`Proxy<Interface>::Create(Handle)`. The qualifier is the last `::` segment
before the method, without template arguments (`Proxy`); the method shall then
be declared on that public API interface. Without a qualifier, any interface in
scope may declare it. Explicit method template arguments are reported as too
many only when every matching declaration has a known finite template parameter
count smaller than the supplied count. A parameter pack, absent or empty template
metadata, or a call-side `...` makes the count unknown. Too few arguments and
argument types are not checked.
```text
' sequence diagram
actor User
participant unit_1
User -> unit_1 : Start()
unit_1 ->> User : OnFinished()
```

```text
' public API diagram
interface IController <<interface>> {
  {abstract} Start(): void
}
interface IListener <<interface>> {
  {abstract} OnFinished(): void
}
```

### Callback values

A public API callback type is an `interface` stereotyped `<<callback>>`
(stereotype comparison is case-insensitive). Its public `operator()` method
defines the callable's argument count:

```text
' public API diagram
interface MessageCallback <<callback>> {
  +operator()(connection: Connection, message: Message): void
}
interface IServer {
  +StartListening(sent_callback: MessageCallback): void
}
```

Parameter types resolve to callback interfaces by their qualified name after
removing `const`, `volatile`, `class`, `struct` and trailing pointer and
reference qualifiers, so `const Callback&` and `Callback* const` name
`Callback`. A qualified spelling such as `b::Callback` selects among callback
interfaces of the same name; the type must identify exactly one callback
interface, otherwise the declaration is reported (see Callback declarations).
The namespace disambiguation applies to resolving parameter types only. Interface
scopes (provided, required, public API) are compared by the last segment of the
interface id, so same-named interfaces of different namespaces are not told
apart there.

In the sequence diagram, name the value passed to the callback parameter:

```text
' sequence diagram
actor App
participant server
App -> server : StartListening(sent_callback)
server -> App : sent_callback(connection, message)
```

The callback message resolves through `StartListening`'s parameter to
`MessageCallback::operator()`. The parameter name may be used even when its
registration is shown in a different diagram. All nonempty callback parameter
names in public interface declarations are available, including names in
duplicate declarations. When the registration appears in
the same diagram, its arguments are bound to API parameters by position: a
plain identifier passed at a callback parameter position binds that name to
the callback type and to the registering actor when method and overload
resolution is unambiguous. Later invocations of that name shall target the
same actor and a callback type the calling element requires.

Registration excludes overloads whose known template parameter limit is exceeded;
remaining candidates must agree on the callback type. An unsuccessful registration
does not replace an earlier binding. Registration continues to use its existing
interface scope without filtering by the call's qualifier.

The registration method is resolved against the public interfaces provided by
the called element. The provided-interface scope restricts which public API
methods may supply a parameter name; the required-interface scope restricts
which callback types may match it. Both scopes keep only interfaces the public
API declares. When a scope is empty after that, or unavailable, that part of
the lookup falls back to the whole public API. A parameter name that resolves
to several required callback types is ambiguous. A name that only resolves to
callback types the element does not require is reported as such.

A registered name takes precedence over a legacy label: a callback labelled
with a bound name is checked as a registered callback value (actor, required
type, argument count) even if the name equals an interface or method of the
public API.

Bindings do not cross diagram boundaries. A later sequential registration of a
name replaces the earlier binding when a callback type can be resolved. If it
cannot, the earlier binding remains. After a combined fragment the bindings
are merged by its kind:

- `alt` with `else`: the bindings any case leaves. A name every case registers
  again does not keep its earlier binding.
- `opt`, `alt` without `else` and `loop`: the bindings of the fragment and of
  the skipped path.
- `break`: the bindings before the fragment. Registrations inside it leave the
  flow and are not visible afterwards.
- `par`: a name keeps its earlier binding unless a branch registers it again,
  in which case the registering branches decide.

A name with more than one distinct callback type or registering actor after
merging is ambiguous. The same callback value registered on several paths is
not.

An argument list is checked against the parameters of the public `operator()`.
A variadic or pack-expansion parameter accepts any number of further
arguments. For example, if `operator()` has two parameters:

| Sequence callback | Argument-count check |
|---|---|
| `on_message` or `on_message()` | Checks zero arguments; reports a mismatch. |
| `on_message(connection, message)` | Checks two arguments; passes. |
| `on_message(...)` or `on_message(connection, ...)` | Skips the count check. |

The `...` placeholder does not skip binding, actor or required-interface checks.
Arguments are counted at the outermost level, so nested calls and template
argument lists do not add to the count. Argument types and the C++
implementation are not checked. Registration binds plain identifiers and identifiers wrapped in `&x`,
`std::move(x)` or `std::forward<T>(x)`; other expressions, `{}` and `...`
placeholders create no binding, while the other arguments of the same call
still bind by position. A variadic API method binds its trailing callback
parameter for any number of further arguments.

Registration uses the written argument positions, including placeholders.

Legacy callback labels that name an interface or one of its methods keep their
existing validation behavior; they are not reinterpreted as callback-value
names or subjected to argument-count checks.

Identical findings are reported once. Calls that differ in their callback
arguments, or in the binding they resolve to, are reported separately.
When an unresolved callback label is a plain identifier that an actor passed
earlier in the same sequence diagram to a public API operation without a
callback-typed parameter at that position, the error carries a hint naming
that registration. The hint only considers calls of the same diagram.
*(Requirement: {requirement:downstream-ref}`Tools.SequenceCallbackValueBinding`)*

### Callback declarations

Whenever a public API diagram is provided, every `<<callback>>` declaration
shall be usable as a callback type:

- The stereotype is only valid on an `interface`. Any other entity carrying it
  is reported, because it would otherwise be ignored silently.
- The interface declares exactly one public `operator()`. Without one the
  argument count is unknown; overloads would give a callback several
  signatures.
- At least one public method of a non-callback public API entity (interface,
  class or struct) takes the interface as a parameter type, resolved as
  described above. An unused callback cannot be registered. Only methods of
  interfaces register callback values for sequence checks.
- A parameter type names exactly one callback interface. A type that matches
  several (for example `Callback` with `a::Callback` and `b::Callback`) is
  reported at the API method; qualify the type or rename an interface.

Declarations of one interface id across several public API diagrams are
merged, so a member-less stub does not hide the declaration with members and
each finding is reported once per interface.

Findings are reported at the declaration of the callback entity.
*(Requirement: {requirement:downstream-ref}`Tools.PublicApiCallbackDeclaration`)*

## Failure Cases

| Failure case | Validation rule |
|---|---|
| Actor call to a method not declared in the public API | Public API Boundary |
| Actor call exceeds every known matching method template parameter count | Public API Boundary |
| Callback to an actor labelled with neither a declared interface/method nor a resolvable callback name | Public API Boundary |
| Bound callback invoked on an actor other than the registering actor | Callback Value Binding |
| Bound callback type is not required by the calling element | Callback Value Binding |
| Callback-value argument count differs from `operator()` | Callback Value Binding |
| Callback parameter name resolves to multiple callback types | Callback Value Binding |
| Callback name has conflicting bindings across branches | Callback Value Binding |
| `<<callback>>` on an entity that is not an interface | Callback Declarations |
| Callback interface without a public `operator()` | Callback Declarations |
| Callback interface with several public `operator()` overloads | Callback Declarations |
| Callback interface no public API method takes as a parameter | Callback Declarations |
| Public API parameter type names several callback interfaces | Callback Declarations |
