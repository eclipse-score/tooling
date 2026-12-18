<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Sequence Diagram Design Guide

For tested examples, see the {doc}`sequence modelling guide </user_guide/unit_design/sequence_diagrams>`.

## Purpose

This specification defines how sequence diagrams are drawn for an architectural
design and a unit design, and which rules the validators apply to them. It follows
UML sequence-diagram semantics. Deviations are listed in
[Deviations from UML](#deviations-from-uml).

The related validators are specified in:

- `component_sequence.md` (units and interface connections)
- `sequence_internal_api.md` (methods, roles, coverage, gate messages)
- `sequence_public_api.md` (actor calls and callbacks against the public API)
- `class_design_sequence.md` (class lifelines and operations)
- `sequence_refinement.md` (zoom and same-level sequence details)

## Lifelines

A lifeline is a `participant` or `actor`. The written name is the identifier
(see `plantuml/parser/docs/element-identifiers.md`); the alias is a local key
for messages.

| Declaration | Meaning | Checked against |
|---|---|---|
| `participant unit_1` | Unit of the architecture, or class of a unit design | Unit ids / class ids |
| `participant comp_a` | Component or SEooC drawn as one black box | Component and SEooC ids |
| `actor User` | Application or user of the SEooC | Public API |
| `participant Platform <<external>>` | Platform or another SEooC (stereotype letter case is ignored) | Not checked |

Rules:

1. Actors and `<<external>>` participants are the environment. They need no
   counterpart in the component or class diagram.
   *(Requirement: {requirement:downstream-ref}`Tools.SequenceEnvironmentParticipants`)*
2. A component or SEooC lifeline stands for all of its units as a black box.
   It is accepted by Identifier Consistency, but it does not exercise the units
   inside it: a unit is covered only by a lifeline of its own or by a message
   that reaches it. Its interfaces are the union of the interfaces of its
   units.
3. Declare every lifeline. An undeclared message endpoint becomes a plain
   `participant` and must then resolve to a unit or class.
4. An `actor` or `<<external>>` declaration in any sequence diagram applies to
   that uid in all sequence diagrams. Declaring one uid as `actor` in one place
   and `<<external>>` in another is an error.
5. A uid declared as `actor` or `<<external>>` shall not name a unit, component
   or SEooC of the component diagram. The environment is outside the described
   architecture; declare the lifeline as a plain `participant` or rename it.
6. A uid that matches both a unit and a component or SEooC is ambiguous and
   is reported instead of being resolved to one of them.

## Messages

The arrow selects the message kind, as in UML:

| Arrow | UML kind | Validated as operation call |
|---|---|---|
| `A -> B : op()` | Synchronous call | yes |
| `A ->> B : op()` | Asynchronous call | yes |
| `B --> A : result` | Reply | no |
| `B -->> A : result` | Reply | no |
| `A -> B ** : op()` | Create message | no |
| `A -> B !! : op()` | Delete message | no |

Only the `>>` and `<<` arrowheads make a call asynchronous. The half
arrowheads `\` and `/` are drawing style and do not change the kind.

Rules:

1. Only the `**` suffix makes a message a create message. A `create B`
   statement is a lifecycle statement for the lifeline `B`; the messages to `B`
   stay ordinary calls and are validated. The `destroy B` statement ends the
   lifeline and is not a message.
2. Operation checks use the structured `message.name`; call parameters are not
   compared with the internal API.
3. Replies carry data back to the caller. Write them as dashed arrows; a
   `return` statement is resolved the same way (it replies to the caller of
   the innermost open activation). They are never matched against an API,
   whatever the label looks like (`Ack`, `Result(x)`).
   *(Requirement: {requirement:downstream-ref}`Tools.SequenceMessageKinds`)*
4. A callback is a call, synchronous or asynchronous, from an element of the
   SEooC to an actor. Its label may name the public-API callback interface, one
   of its methods, or a callback parameter/value name as specified in
   `sequence_public_api.md`.

### Structured input contract

The FlatBuffers reader requires a structured label and its raw text for every
interaction, with no text-parsing fallback. Transport integrity does not prove
valid call syntax or agreement between a type expression and its raw text.
Message classification uses `Interaction.kind`; replies and create/delete
messages ignore call syntax results and errors.

Call and template argument lists are `Listed` or `Malformed`; omitted and
explicitly empty lists share an empty `Listed` value. Bare callback labels and
labels with `()` undergo the same zero-argument arity check. Refinement projects
empty call lists to `None`, leaving argument matching unconstrained.

Malformed labels add no syntax finding and cannot establish callback bindings
or refinement links. Reliably recognized names remain available to name-only
checks; empty or unrecognized names are skipped.

## Gates, Found and Lost Messages

A message with no sender (`[-> B : op()`, found) or no receiver
(`A ->] : op()`, lost) is a call from or to an unspecified environment, as
the UML gate.

- A found message to an element shall use a method declared on an interface
  the element provides, either in the internal API or in the public API. A
  method that is not declared on a provided interface is an error.
- A declared found message counts as a use of the method for Interface
  Coverage; a rejected one does not.
- A lost message is not checked and does not count for Interface Coverage.
- A gate message is not checked for an interface connection between units.
  *(Requirement: {requirement:downstream-ref}`Tools.SequenceGateMessages`)*

Use a gate when the partner is intentionally unspecified. Use `actor` or
`<<external>>` when the partner is known.

## Public API Boundary

When a public API is declared, messages between an actor and the SEooC are
checked against it, whether or not internal API diagrams are declared
(`sequence_public_api.md`).
*(Requirement: {requirement:downstream-ref}`Tools.SequencePublicApiBoundary`)*

- Actor to SEooC element (or component, SEooC): the called method shall be
  declared on a public API interface the element provides.
- SEooC to actor (callback): the label shall name a public API interface the
  element requires, one of its methods, or a resolved callback parameter/value
  name.

The scope comes from the component diagram: an element provides a public
interface when it is bound with `)-` and requires it when bound with `-(`.
If the component diagram is missing, or the element binds no public interface,
the check falls back to the whole public API and compares names only.

Messages to `<<external>>` participants are not checked: the interface of a
platform is not part of the SEooC. Without a declared public API the boundary
check is skipped.

## Internal Calls

Calls between units, between a unit and itself, and between a unit and a
container are checked as in `sequence_internal_api.md`:

- the method is declared on a shared interface (Method-Name Consistency),
- the caller requires and the callee provides it (Role Consistency),
- every declared method is called at least once (Interface Coverage); calls
  from or to actors and `<<external>>` participants do not count.

A call with a container lifeline needs a shared interface with its partner,
using the interfaces of the units inside the container. The method shall be
declared on one of the shared interfaces, in the internal API or in the public
API. Roles are not checked, because a container has no interface roles of its
own. The call does not exercise the interface connection between two units
inside the container. Calls with an environment participant are skipped by
the unit-pair checks.

## Zoom into a Black Box

A call into a SEooC, component or unit can be refined by another sequence
diagram that repeats the call from the same sender to a direct child and shows
what happens inside (`sequence_refinement.md`). Use the same sender and
method; the diagrams need no marker. The detail may be in any architectural
design of the same dependable element.

```text
' sample_library.puml (overview)
App -> sample_library : GetNumber()
sample_library -> Platform : Log()
sample_library --> App : number

' sample_library_component.puml (detail, one level deeper)
App -> component_example : GetNumber()
component_example -> Platform : Log()
component_example --> App : number
```

Every call the black box makes to an element outside it or to its environment
shall also appear in at least one detail. A detail shall not use architecture elements outside the
refined element, except partners the overview shows. Reply with `-->` or
`return` (or `deactivate`) so that the end of the call is clear.

## Same-Level Detail

A black-box call can also link to a detail that keeps the same sender,
receiver, method and call kind, and adds calls originating from the receiver
or its descendants. The detail call must lead its diagram; the overview window
must contain no such calls. Synchronous windows must close; asynchronous
windows require `ref over <receiver> : score-window-end` on every path.
Unclosed windows are not linked and do not create same-level closure findings.
Matching is automatic and can link unrelated scenarios with identical calls.
Unlike zoom, the detail may call other architecture elements without showing
them in the overview. Normal sequence and API validation still applies.

## Unit Design

In a unit design, lifelines are classes. Actors and `<<external>>`
participants are skipped by Participant-Class Consistency; messages to them
are skipped by Message-Operation Consistency.

## C++ Modelling

Calls target the object's class in unit design, or a shared interface in
architectural design. Self-calls may use private methods; inherited methods
may be called unless private in the base. Static methods use the class lifeline.

Sequence operation checks match names, not overload signatures. Explicit method
template arguments are stored but excluded from name queries and not inferred
or compared. `operator()` retains its parentheses. Sequence refinement
additionally compares call arguments where both calls provide them.
Use a qualified participant name and an alias for namespaced classes.

`alt`, `opt`, `loop`, `par` and `break` contain validated calls. Calls inside
`critical` are not validated. Use the modelling guide for tested examples.

(deviations-from-uml)=
## Deviations from UML

| UML | Here | Reason |
|---|---|---|
| Any lifeline may be a role | Lifelines are units, classes, containers, actors or `<<external>>` | Traceability to the architecture |
| Return values on the call arrow | Reply messages are not checked | Operation signatures are in the class design |
| Combined fragments (`alt`, `loop`, `opt`) | Parsed; branches are validated like straight-line messages | Coverage needs all branches |
| Interaction use (`ref`) | `arch-ref` is followed for sequence refinement; other references are not expanded | Traceability to refinement diagrams |
| Parameters on a call | API checks compare only the operation name; refinement also compares arguments when both calls provide them | Types are not part of the sequence |
