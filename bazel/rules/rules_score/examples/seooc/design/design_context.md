<!-- ----------------------------------------------------------------------------
  Copyright (c) 2025 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# Design Context: Sample SEooC

Background material provided to the AI reviewer as read-only reference. It is
**not** graded; it only helps the reviewer interpret the architecture under
review.

## Scope

This is a Safety Element out of Context (SEooC). The component is developed
without a concrete vehicle-level item, so assumptions of use (AoU) stand in for
the missing system context.

## Components

- The static design (`static_design.puml`) describes the component structure and
  its public interfaces.
- The dynamic design (`dynamic_design.puml`) describes the runtime interaction
  between the component and its environment.
- The public API (`public_api.puml`) defines the interfaces exposed to
  integrators.

## Files of one view

Several files of one view describe one design; read them together.

| View | Files | Relation |
|------|-------|----------|
| `static` | `overview_design.puml`, `static_design.puml`, `sub_component_design.puml` | The overview nests `component_example` under the SEooC without a body; `static_design.puml` declares its content without a wrapper and `sub_component_example` without a body; `sub_component_design.puml` declares the content of `sub_component_example` without a wrapper. Each is matched by name, element type and stereotype and anchored transitively. The overview aliases `component_example` as `CE`, the detail does not |
| `internal_api` | `internal_api.puml`, `internal_api_detail.puml` | `InternalInterface` is a reference in the first file, its operations are in the second |
| `dynamic` | `dynamic_cast.puml`, `dynamic_design.puml` | The cast declares the participants, the scenario uses their names |
| `dynamic` (zoom) | `get_number_seooc.puml`, `get_number_component.puml`, `get_number_unit.puml` | One call, `GetNumber()` from `App`, shown at SEooC, component and unit level; each level is a call into a direct child of the previous callee |
| `dynamic` (same level) | `get_number_unit_overview.puml`, `get_number_unit.puml` | The same unit-level call, without and with interactions |
| `dynamic` (same level, async) | `get_data_async_overview.puml`, `get_data_async.puml` | An asynchronous call whose window ends at `score-window-end`, without and with interactions |
| `dynamic` (`arch-ref`) | `get_data_variants.puml`, `get_data_cached.puml`, `get_data_live.puml` | An `alt` whose cases are refined by `ref over unit_2 : arch-ref <diagram>` |


## Assumptions of Use

- Integrators are responsible for satisfying the documented assumptions of use
  before relying on the component's safety claims.
- The execution environment provides the resources declared in the static
  design.
