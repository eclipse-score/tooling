<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Class mapping

The API projection produces CLSD and class JSON from `api_design`.
See the [package README](../../README.md) for setup, output selection, and shared diagnostics.
Examples below are separate fragments inside `package Example` with the SCORE vocabulary imported.

## Interfaces and operations

Internal API port definitions specializing `InternalApiPortSCORE` produce class metamodel interface
entities when they contain operations. API inputs may declare the contracts directly or reach them
through parts and ports, including inherited members and referenced library definitions.
An interface without operations produces no class entity, but can still have a component interface
node when bound by a port.

Interface IDs use declaration scope, such as `Example.API`. For allowed declaration locations and
component bindings, see [interface declaration scope](component_mapping.md#interface-declaration-scope).

Action usages, including calculation usages, become methods. Action definitions can supply signatures,
but do not become methods on their own. Operation direction does not filter methods; parameter
directions are retained separately.

## Parameters and types

Parameters may be declared inline or inherited from an operation definition or interface.
Only SDK-recognized parameters are included, not every member of the operation.

```sysml
part def Device;
port def Callback;
port def API :> InternalApiPortSCORE {
    out ref action call {
        in part device : Device;
        inout port callback : Callback;
        out ref result;
        attribute local;
    }
}
```

The method is `call`, even though the operation itself has `out` direction:

| Parameter | Type text | Direction |
|-----------|-----------|-----------|
| `device` | `Example::Device` | In |
| `callback` | `Example::Callback` | InOut |
| `result` | Absent | Out |

`local` is not a parameter. Effective types come from the SDK, including inherited typing;
when the SDK supplies no type or direction, the corresponding field remains absent.

Multiple parameter types are retained as qualified names in `raw_text`. For example,
`in ref value : First, Second;` produces `Example::First, Example::Second`.
This preserves a SysML type list; it does not claim C++ intersection-type semantics.

## Names, visibility, and abstract methods

- Operations and ordinary parameters use effective names, including names inherited through
  redefinition. For example, `:>> call` and `:>> value` retain `call` and `value`.
- Public, private, and protected visibility are retained. Unspecified operation visibility defaults
  to Public. Method visibility is not the same as a public API contract classification.
- A method is abstract if the operation itself or any of its effective action definition types
  is abstract, including types inherited through redefinition.

## Return values

An ordinary `out` parameter stays in the parameter list, regardless of its name.
Only a parameter owned through the SDK's `ReturnParameterMembership` supplies a method's return
type and return multiplicity. It may be anonymous.

```sysml
attribute def Number;
calc def Op {
    return : Number[0..1];
    out attribute result : Number;
}
port def API :> InternalApiPortSCORE {
    in calc call : Op;
}
```

| Declaration | Method output |
|-------------|---------------|
| `out attribute result : Number;` | Parameter `result`, type `Example::Number`, direction Out |
| `return : Number[0..1];` | Return type `Example::Number`, return multiplicity `0..1` |

The name `result` does not identify a return value. Multiple return parameters are rejected.

## Multiplicities

Multiplicity describes the number of values a parameter or return may contain, not the number
of operation calls. Explicit multiplicities use the SDK's exact integer cardinality query:

| Declaration | Metamodel multiplicity |
|-------------|------------------------|
| No multiplicity | Absent |
| `[2..2]` | `2` |
| `[0..1]` | `0..1` |
| `[*]` | `0..*` |
| `[9007199254740993]` | `9007199254740993` |

Undeclared multiplicities are not replaced with an implicit `1`. Exact integer handling avoids
floating-point rounding. Unevaluable bounds and finite counts outside the SDK's `i128`
(signed 128-bit integer) query range are rejected.

## Limits and diagnostics

Public API operations are unsupported. Interface data members and action execution bodies are
not projected into method signatures.

Conversion rejects incomplete inheritance, duplicate interface IDs, operations or ordinary parameters
without effective names, and unresolved or unsupported signature properties. Missing optional types,
directions, or undeclared multiplicities are distinct from SDK query failures; failures are not
silently converted to absent values.

See the [mapping implementation](../src/class.rs) and [class tests](../tests/class_test.rs).
