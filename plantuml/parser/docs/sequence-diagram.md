<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Sequence Diagram Support Guide

This guide describes the syntax and semantics currently supported by the PlantUML sequence diagram parser and resolver. The goal is to produce sequence interactions that can be consumed by the logical model, rather than only rendering a diagram.

**Recommended guidelines:**

- Declare participants explicitly.
- Use aliases consistently after declaring them.
- Use exactly one arrowhead for each message.
- Split complex lifecycle actions into individual actions.
- Explicitly close every group with `end`.

## Minimal valid example

The following example uses only structures that are fully modeled and can be used as a starting point for a new file:

```text
@startuml OrderFlow

actor Client
participant OrderService <<service>>
database Orders

Client -> OrderService : submit(order)
activate OrderService

alt order is valid
    OrderService -> Orders : save(order)
else order is invalid
    OrderService --> Client : rejected
end

deactivate OrderService
@enduml
```

After resolution, this example contains a participant table, message interactions, activation/deactivation actions, and a conditional branch node with two branches.

## Supported and modeled content

### Participants

The following participant declaration forms are supported:

```text
participant Service
participant OrderService <<service>>
participant "orders::OrderService" as OrderService
actor User
participant Platform <<external>>
```

The written name is the participant identity and must be an identifier path (letters, digits and `_`, separated by `.` or `::`). A free-text name such as `participant "Order Service" as OrderService` is rejected. The alias is only a local reference key; use it, or the declared name when there is no alias, in messages. See [Element Identifiers](element-identifiers.md) for how the identifier is built from the name and why the qualified form
`"package::Component::Unit"` is needed for diagrams that must link to a
component or class diagram.

The name, alias, `uid`, participant type, and stereotype are written to the logical model.

```text
participant "orders::OrderService" as OrderService
Client -> OrderService : correct()
```

After declaring an alias, subsequent messages, lifecycle commands, and `ref` blocks must use that alias consistently. Referring to the name of an aliased participant instead is rejected.

Undeclared message endpoints are automatically created as regular `participant` instances. This is convenient for short diagrams, but explicit declarations are recommended for production diagrams to preserve participant type, stereotype, and stable source locations.

#### Sharing participants across files

When several scenario files belong to one view (the `dynamic` view of an `architectural_design` or `unit_design`), declare the participants once in a cast file and reference them from the scenarios by alias:

```text
' cast.puml
participant "orders::OrderService" as OrderService

' scenario.puml
Client -> OrderService : correct()
activate OrderService
```

A message endpoint or `create` target that the scenario does not declare resolves to the explicit participant declarations of the other files, matched by alias, else by name. A local declaration wins. Two other files declaring the same key with different identifiers are an `AmbiguousParticipantReference` error. `activate`, `deactivate`, `destroy` and `ref over` do not look into other files. A file with only messages is detected as a component diagram, so give each scenario `activate` or a participant of its own. See [Element Identifiers](element-identifiers.md#4-several-files-one-view).

### Messages and arrow direction

Messages with exactly one arrowhead are supported.

```text
A -> B : A call B with a solid line
A --> B : A call B with a dashed line
A <- B : B call A with a solid line   // not recommended
A <-- B : B call A with a dashed line // not recommended
```

The resolver determines the sender and receiver from the arrow direction. Reverse arrows such as `<-` are not recommended. Line styles and arrow decorations do not change the sender/receiver relationship. The message text follows the colon and may be omitted:

```text
Service -> Worker : process(item)
Worker --> Service :result
```

The line style and arrowhead select the message kind, as in UML:

| Arrow | Kind |
|-------|------|
| `A -> B` | synchronous call |
| `A ->> B` | asynchronous call |
| `A --> B`, `A -->> B` | reply |
| `A -> B **` | create |
| `A -> B !!` | delete |

Half arrowheads (`\`, `/`) only change the drawing; the message stays a synchronous call.

A `create B` statement only declares the participant and emits a lifecycle node. It does not change the kind of any message; a create message needs the `**` suffix. The `destroy B` statement ends the lifeline and is not a
message.

All kinds are resolved as an `Interaction` with the sender and receiver of the
arrow and a `kind`. Validators treat only synchronous and asynchronous messages
as operation calls; replies, create and delete messages are not matched against
an API. A response that only needs to be shown in the PlantUML diagram can use
`return`:

```text
Service -> Worker : process(item)
return result
```

The parser accepts `return result`. The resolver turns it into a reply from the receiver of the innermost open activation (`++` or `activate`) to its caller, here `Worker --> Service : result`. A `return` without an open activation, or after an `activate` that no call precedes, produces no node. `autoactivate on` is ignored: use `++` or `activate`.

Activations follow the groups: `opt`, `loop`, `break` and `alt` without `else` leave the open activations unchanged after the group, `alt` with `else` keeps what any case leaves open, `par` keeps what every branch leaves open. A `return` inside `critical` is ignored, as the content of `critical` is dropped.

Self-messages, messages with a missing endpoint, and lost/found markers are supported:

```text
Service -> Service : retry()
--> Service : incoming request
Service --> : outgoing response
[-> Service : incoming from outside
Service -->] : outgoing to outside
```

Messages with missing endpoints and lost/found markers (`[`, `]`, and `?`) are represented with a `null` endpoint in the logical model (a UML gate) and do not create user-declared participants. Validators treat the `null` endpoint as an unspecified environment. When the partner is known, declare an `actor` or a `participant ... <<external>>` instead.

### Call labels

Every message carries a structured `CallLabel`. Its `raw_label` preserves the
original text; omitted and empty text both become an empty string.

Labels capture qualifiers, method names, template arguments, call arguments and
standalone `...` placeholders:

| Label | Parsed result |
|-------|---------------|
| `Foo` | Name `Foo`, empty `Listed` arguments |
| `Foo()` | Name `Foo`, empty `Listed` arguments |
| `Box<T>::Foo<U>(x)` | Qualifier `Box<T>`, name `Foo`, template argument `U`, argument `x` |
| `operator()(x)` | Name `operator()`, argument `x` |
| `Foo(x,)` | Name `Foo`, arguments `Malformed` |

Argument lists are either `Listed` or `Malformed`. Omitted and explicitly empty
call or template argument lists have the same empty `Listed` value; `raw_label`
preserves their spelling.

The shared parser uses the common pest grammar for names, nested delimiters,
quotes, argument splitting and recovery. Tight argument templates require balanced
lookahead and a punctuation/end continuation; spaced or unbalanced candidates
remain expressions. Explicit method and qualifier templates remain strict.
Type enrichment is independent and conservative; this is not a full C++ parser
and performs no name resolution, template deduction or default-argument inference.

The common grammar supplies the ellipsis rule used by call and class grammars.
Call identifiers remain Unicode-aware and cannot start with a Unicode number;
diagram identifiers retain their ASCII policy. Quote wrappers remain independent:
calls escape any following character, `STRING` recognizes escaped double quotes, and
`quoted_string` does not interpret escapes. The compound-atomic call entry retains
recovery nodes while disabling implicit diagram whitespace/comment skipping;
spacing and comment-like text inside labels are not discarded.

Malformed labels retain parse errors without adding parser findings. See the
[structured input contract](../../../validation/core/docs/specifications/sequence_design.md#structured-input-contract)
for validation transport and malformed-label handling.

The wire layout is incompatible with previous outputs: regenerate sequence
artifacts and upgrade producers and consumers together.

### Lifecycle

Standalone commands and message suffixes are supported. Each action with a concrete participant target produces a lifecycle node. Lost/found endpoints have no participant target and therefore do not produce a corresponding lifecycle node.

```text
create Worker
activate Worker
deactivate Worker

Worker ++
Worker --

Service -> Worker ++ : activate Worker
Worker -> Repository ** : create Repository
Repository --> Worker -- : response
Service -> Worker !! : destroy Worker
```

Message suffixes apply as follows:

| Suffix | Action | Target |
|---|---|---|
| `++` | activate | Message receiver |
| `--` | deactivate | Message sender |
| `**` | create | Message receiver, before the interaction |
| `!!` | destroy | Message receiver |

Standalone `create`, `activate`, `deactivate`, and `destroy` commands are recommended. Message suffixes are suitable when the action is strictly bound to a single message.

The `create` command may also specify a participant type, name, alias, and stereotype, for example `create database "event_store::Events" as Events <<storage>>`. These participant properties are preserved in the participant model.

Combined suffixes are supported. The resolver creates lifecycle nodes in the source-code order of the suffixes. `**` creates the participant before the message interaction; other actions are created after the interaction. For example:

```text
Service -> Worker --++ : response // not recommended
```

is equivalent to the following logical nodes:

```text
Interaction(Service -> Worker)
Lifecycle(Service, Deactivate)
Lifecycle(Worker, Activate)
```

Here, `--` applies to the message sender, while `++` and `!!` apply to the message receiver. Combined suffixes should still be used only when their semantics and order are clear.

Within the same logical block or branch, the resolver prohibits using a participant after `destroy` through a message, reference, `activate`, or `deactivate`. A destruction state inside a branch does not propagate outside that branch. To explicitly make the participant usable again, first use `create`, or recreate it with a single `**` suffix:

```text
create Worker
destroy Worker
create Worker
Service -> Worker : usable again
```

### Control structures

Nested `alt`, `opt`, `loop`, `par`, `break`, and `group` structures are supported. `alt`, `opt`, `loop`, `par`, and `break` produce logical nodes; `group` is only a transparent container. Labels are retained as conditions, loop conditions, parallel-branch labels, or break reasons. `critical` is accepted by the parser but is not part of the current logical model.

```text
// alt-else
alt cache hit
    Client -> Service : return cached value
else cache miss
    Client -> Service : fetch value
end

// opt
opt tracing enabled
    Service -> Audit : record()
end

// loop
loop while pending
    Client -> Service : poll()
end

// par-else
par primary path
    Service -> Worker : dispatch()
else audit path
    Service -> Audit : record()
end

// break
break invalid request
    Service --> Client : rejected
end
```

Rules:

- The current version accepts `critical` syntax and checks its group closure, but does not create a logical node; its contents do not enter the logical model.
- `else` is allowed only in `alt` and `par`. Using it in `opt`, `loop`, `break`, or `group` produces an error.
- An `else` in `alt` creates an additional conditional branch; an `else` in `par` creates an additional parallel branch.
- Every group must be closed with `end`. The untyped form `end` and a matching form such as `end loop` are both allowed.
- A typed end statement must match the innermost group, so `loop ... end alt` is invalid.
- `group` can improve diagram readability, but it is transparent in the logical model: its interactions are promoted to the outer level. Use `alt`, `opt`, `loop`, `par`, or `break` when downstream tools need to understand business control flow.

### Reference blocks

Single-line and multi-line `ref over` blocks are supported. The participant list and reference text are retained:

```text
ref over Service, Worker : shared behavior

ref over Service, Worker
    See the separate retry sequence.
end ref
```

It is recommended that participants in a `ref` block are established by a declaration, message, or `create` first. A `ref` block does not create implicit participants. Referencing a destroyed participant produces an error.

## Content accepted but not included in the logical model

The following syntax is accepted or skipped during parsing for compatibility with existing PlantUML source files. The resolver does not create logical nodes for it or retain its visual effects. Do not rely on this syntax to express business semantics that downstream tools must understand.

In particular, the current logical model does not support `critical`. The parser accepts it, but the resolver does not create a critical-section logical node. Use a supported explicit message or control structure when the business meaning must enter the logical model.

| Category | Accepted example | Current behavior |
|---|---|---|
| Participant order and colors | `participant Service order 1 #LightBlue` | Parsed, but order and color are ignored |
| Lifecycle colors | `activate Service #LightBlue`, `Service -> Worker ++ #gold` | Parsed, but color is ignored |
| Parallel message marker | `&Service -> Worker : parallel call` | Parsed, but the parallel marker is ignored; use a `par` block for modeled parallel control flow |
| Visual grouping | `group Deployment ... end group` | Contents are retained, but no `group` container node is created |
| Critical section | `critical exclusive ... end` | Syntax and group balance are checked, but its contents do not enter the logical model |
| Return command | `return result` | Resolved as a reply to the caller of the innermost open activation; no node without one |
| Title, legend, sprite, and transformation | `legend ... end legend`, `sprite ...` | Ignored |
| Preprocessing and display settings | `!pragma`, `!function`, `skinparam`, `autonumber`, `autoactivate`, `footbox` | Ignored |
| Layout and visibility | `box ... end box`, `minwidth`, `rotate`, `hide`, `show`, `== section ==`, `...`, `delay` | Ignored |

## Resolver errors

### Messages with no unique direction

A message must have exactly one arrowhead. Bidirectional or directionless arrows produce an error during resolution:

```text
A <--> B : invalid
A -- B : invalid
```

In addition to invalid message directions, the resolver rejects sequence diagrams in the following cases:

| Case | Example or description | Recommended fix |
|---|---|---|
| Unclosed group | `alt ...` without `end` | Add an end statement for every `alt`, `opt`, `loop`, `par`, `break`, `group`, or `critical` |
| Mismatched group end | `loop ... end alt` | Make the end statement match the innermost group type |
| `else` in an invalid group | `opt ... else ... end` | Use `else` only in `alt` or `par` |
| Use of a destroyed participant | Sending a message or executing `ref`, `activate`, or `deactivate` after `destroy Worker` | Use `create Worker` first or reorder the interaction |

These errors usually include the source file and line number. The repository also provides corresponding error cases, including:
- [invalid message direction](../integration_test/sequence_diagram/invalid_message_direction/invalid_message_direction.puml)
- [an unclosed group](../integration_test/sequence_diagram/invalid_unterminated_group/invalid_unterminated_group.puml)
- [an invalid `else`](../integration_test/sequence_diagram/invalid_else_in_opt/invalid_else_in_opt.puml)
- [a mismatched group end](../integration_test/sequence_diagram/invalid_mismatched_group_end/invalid_mismatched_group_end.puml)
- [use of a participant after destruction](../integration_test/sequence_diagram/invalid_destroyed_participant_use/invalid_destroyed_participant_use.puml)

## Authoring checklist

Use the following checklist when submitting a sequence diagram:

1. The file starts with `@startuml` and ends with `@enduml`.
2. Important participants are declared explicitly, with identifier-path names (an alias only for long or qualified names).
3. Once an alias is declared, references use that alias consistently to avoid creating a separate implicit participant.
4. Every message has exactly one arrowhead. Use `return` only after a call that activates its receiver (`++` or `activate`); otherwise it produces no reply.
5. Combined message suffixes have clear semantics and order. `--` applies to the sender, `++` and `!!` apply to the receiver, and `**` creates the receiver before the interaction.
6. Every control structure is closed, and `else` appears only in `alt` or `par`.
7. A participant is not used after `destroy` unless it is created again first.
8. Interactions that downstream tools must understand use only structures described as supported and modeled; visual-only directives do not carry business semantics.
9. A scenario that relies on a shared cast file contains `activate` or a participant of its own, so it is detected as a sequence diagram.

## Related test cases

The repository provides runnable end-to-end examples:

- [Complete sequence diagram](../integration_test/sequence_diagram/comprehensive_sequence_test.puml)
- [Lifecycle](../integration_test/sequence_diagram/sequence_lifecycle_nodes/sequence_lifecycle_nodes.puml)
- [Conditional branch](../integration_test/sequence_diagram/sequence_branch_node/sequence_branch_node.puml)
- [Parallel branch](../integration_test/sequence_diagram/sequence_parallel_node/sequence_parallel_node.puml)
- [Loop](../integration_test/sequence_diagram/sequence_loop_node/sequence_loop_node.puml)
- [Reference](../integration_test/sequence_diagram/sequence_reference_node/sequence_reference_node.puml)
