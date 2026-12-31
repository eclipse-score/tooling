<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Component mapping

The component projection produces COMD and component JSON from `component_design`.
See the [package README](../../README.md) for setup, output selection, and shared diagnostics.
Examples below are fragments inside `package Example` with the SCORE vocabulary imported.

## Parts and SCORE classification

Outermost part usages in component inputs form an architecture forest. SCORE classification adds
stereotypes; it is not an export whitelist. SEooCs, components, and units can appear independently.

| Classification | Component metamodel type | Stereotype |
|----------------|--------------------------|------------|
| `ArchitectureDesignSCORE` | Package | None |
| `SEooCSCORE` | Package | `SEooC` |
| `ComponentSCORE` | Component | `component` |
| `UnitSCORE` | Component | `unit` |
| No SCORE classification | Component | None |

A part usage may have no explicit type or one `PartDefinition`. Multiple explicit part typings
are rejected. Definitions supply inherited members but do not create architectural instances.

```sysml
part def U :> UnitSCORE;
part def Other {
    part child;
}

part unit : U;
part untyped {
    part nested;
}
part typed : Other;
```

| Part node ID | Stereotype |
|--------------|------------|
| `Example.unit` | `unit` |
| `Example.untyped` | None |
| `Example.untyped.nested` | None |
| `Example.typed` | None |
| `Example.typed.child` | None |

`U` and `Other` are not nodes. Untyped usages expand their own members; typed usages also expand
inherited definition members. Multiple inheritance of definitions is supported when inheritance
is complete and SCORE classification is unambiguous.

## Paths, containment, and inheritance

- IDs combine package scope and usage names, not UUIDs or type names. Names have no ASCII
  identifier restriction.
- Reusing a definition creates separate instance paths, such as `Example.system.primary.reader`
  and `Example.system.backup.reader`. Inherited members retain those instance-relative paths.
- Packages are retained only as ancestors of exported usages or bound interfaces. Empty and
  definition-only packages are omitted.
- Architecture design usages remain unstereotyped containers, including nested designs.
- Top-level usages may be non-composite; expanded child parts must be composite. Recursive
  composition and duplicate generated paths are errors.
- SCORE hierarchy constraints are checked by downstream validation, not by requiring a SEooC root.

## Interface bindings

Port usages create bindings on their owners, not separate nodes. Each port must have exactly one
explicit port definition specializing `PublicApiPortSCORE` or `InternalApiPortSCORE`.

| Port typing | Binding role | Target |
|-------------|--------------|--------|
| `port api : Contract;` | Provided | Original contract |
| `port api : ~Contract;` | Required | Original contract |

The SDK's port-definition metaclass determines the role. Conjugation resolves through
`originalPortDefinition`; it does not create a second interface node.

Inherited ports are included. Bindings are deduplicated per owner by contract and role, so the same
contract can have both a Provided and a Required binding. Interface IDs and binding targets use
the declaration scope; equal leaf names in different packages remain distinct.
Bindings are resolved after all architectural parts are expanded, so a contract's owning
part may be declared after a consumer.

Public API ports must belong to a SEooC. Internal API ports may belong to architectural parts.
Architecture design containers cannot own ports. Bound contracts create component interface nodes;
internal API method signatures are described in [class mapping](class_mapping.md).

## Interface declaration scope

Declare contracts in a package/namespace or an architectural part usage. A contract declared inside
a part usage retains that instance as its parent.

Port usages inside part definitions are supported:

```sysml
port def API :> InternalApiPortSCORE;
part def Reader :> UnitSCORE {
    port api : API;
}
part reader : Reader;
```

Interface definitions inside part definitions are unsupported:

```sysml
part def Reader :> UnitSCORE {
    port def API :> InternalApiPortSCORE;
    port api : API;
}
part reader : Reader;
```

This is a projection limitation, not an invalid SysML declaration. A definition is a reusable type,
not an exported instance; its namespace cannot simply be replaced with one instance's path.
Keep the contract outside the part definition and reference it from the ports.

## Connections and rejected constructs

Binary `connect` statements must resolve to contained parts' internal ports with the same original
contract and opposite roles. Both endpoints must have exported bindings. COMD stores those bindings,
not explicit connection edges.
Connections may be declared inside a part, a package/namespace, or the global scope.
All connections are checked after the part tree and interface bindings are complete.
See the [internal binding example](../../integration_test/cases/adapter/internal_interface_binding/arch_design.sysml).
The [forward binding example](../../integration_test/cases/adapter/forward_interface_binding/arch_design.sysml)
declares the consumer before the part owning its contract.

Conversion rejects:

- Conflicting SCORE classifications or incomplete inheritance.
- Unsupported projected children, including attributes; supported child kinds are parts, ports,
  and binary connections.
- Imported or non-owning architecture features and part, port, or connection redefinitions.
- Port usage features and public interface features. Public API operations and general connections
  are unsupported.

See the [mapping implementation](../src/component.rs), [model queries](../src/model.rs),
and [component tests](../tests/component_test.rs).
