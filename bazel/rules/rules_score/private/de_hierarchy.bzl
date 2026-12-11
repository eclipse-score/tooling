# *******************************************************************************
# Copyright (c) 2025 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache License Version 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0
#
# SPDX-License-Identifier: Apache-2.0
# *******************************************************************************

"""Component and unit traversal for dependable-element documentation."""

load("//bazel/rules/rules_score:providers.bzl", "ComponentInfo", "UnitInfo")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_path")

def _add_unit(units, unit_target):
    """Add `unit_target` to `units` by doc path; fail if another unit owns that path."""
    unit_path = label_path(unit_target.label)
    existing = units.get(unit_path)
    if existing != None and existing.label != unit_target.label:
        fail("units {} and {} share the doc path '{}'; rename one of them".format(
            existing.label,
            unit_target.label,
            unit_path,
        ))
    units[unit_path] = unit_target

def collect_units(components, visited_units = None):
    """Iteratively collect all units from components, handling nested components.

    Uses a stack-based approach to avoid Starlark recursion limitations.

    Args:
        components: List of component targets
        visited_units: Dict of unit doc paths already visited (for deduplication)

    Returns:
        Dict mapping unit doc paths (see label_path) to unit targets
    """
    if visited_units == None:
        visited_units = {}

    # Process components iteratively using a work queue approach
    # Since Starlark doesn't support while loops, we use a for loop with a large enough range
    # and track our own index
    to_process = [] + components

    for _ in range(1000):  # Max depth to prevent infinite loops
        if not to_process:
            break
        comp_target = to_process.pop(0)

        # Check if this is a component with ComponentInfo
        if ComponentInfo in comp_target:
            comp_info = comp_target[ComponentInfo]

            # Process nested components
            nested_components = comp_info.components.to_list()
            for nested in nested_components:
                # Check if nested item is a unit or component
                if UnitInfo in nested:
                    _add_unit(visited_units, nested)
                elif ComponentInfo in nested:
                    # Add nested component to queue for processing
                    to_process.append(nested)

    return visited_units

def walk_hierarchy(components):
    """Returns root components and the units collected below them.

    Args:
        components: List of root component targets.

    Returns:
        struct(components, units): `components` unchanged and the dict from `collect_units`.
    """
    return struct(components = components, units = collect_units(components))

def hierarchy_unit_paths(component):
    """Returns the unit paths below `component` in declaration order, including repeated references.

    Args:
        component: Component target.

    Returns:
        List of unit doc paths; a unit reachable along several paths is listed once per path.
    """
    paths = []
    for child in component[ComponentInfo].components.to_list():
        if UnitInfo in child:
            paths.append(label_path(child.label))
        elif ComponentInfo in child:
            paths.extend(collect_units([child]).keys())
    return paths
