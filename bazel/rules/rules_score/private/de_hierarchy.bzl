# *******************************************************************************
# Copyright (c) 2026 Contributors to the Eclipse Foundation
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
"""Traversal of the component and unit hierarchy of a dependable element."""

load("//bazel/rules/rules_score:providers.bzl", "ComponentInfo", "UnitInfo")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_path")

MAX_COMPONENTS = 1000

def walk_graph(roots, kind_of, children_of, limit = MAX_COMPONENTS):
    """Walks the components below `roots` breadth-first, visiting each component once.

    Args:
        roots: Targets to start from; only components are walked.
        kind_of: Function mapping a target to "component", "unit" or None.
        children_of: Function mapping a component to its child targets.
        limit: Maximum number of components that may be visited.

    Returns:
        struct(components, units, conflicts, overflow): the visited components in visiting
        order, the units by documentation path, the messages for distinct units sharing a
        documentation path, and whether more than `limit` components exist.
    """
    components = {}
    units = {}
    conflicts = []
    pending = []

    def enqueue(candidates):
        for candidate in candidates:
            key = str(candidate.label)
            if kind_of(candidate) == "component" and key not in components:
                components[key] = candidate
                pending.append(candidate)

    enqueue(roots)
    visited = 0
    for _ in range(limit):
        if visited == len(pending):
            break
        component = pending[visited]
        visited += 1
        children = children_of(component)
        for child in children:
            if kind_of(child) != "unit":
                continue
            unit_path = label_path(child.label)
            existing = units.get(unit_path)
            if existing != None and existing.label != child.label:
                conflicts.append("units {} and {} share the doc path '{}'; rename one of them".format(
                    existing.label,
                    child.label,
                    unit_path,
                ))
            else:
                units[unit_path] = child
        enqueue(children)

    return struct(
        components = components.values(),
        units = units,
        conflicts = conflicts,
        overflow = visited < len(pending),
    )

def component_unit_paths(component, kind_of, children_of, limit = MAX_COMPONENTS, nested_paths = None):
    """Returns the documentation paths of the units below `component`, in declaration order.

    Direct units come where they are declared; the units of a nested component are inserted
    at its position. A unit reachable twice is listed once. Path clashes and overflow of the
    whole hierarchy are rejected by `walk_hierarchy`, so the nested walks ignore them.

    Args:
        component: Component target to list the units of.
        kind_of: Function mapping a target to "component", "unit" or None.
        children_of: Function mapping a component to its child targets.
        limit: Maximum number of components that a nested walk may visit.
        nested_paths: Optional dict shared between calls; caches the unit paths of each
            nested component so that it is walked once.

    Returns:
        List of documentation paths.
    """
    nested_paths = {} if nested_paths == None else nested_paths
    ordered = {}
    for child in children_of(component):
        kind = kind_of(child)
        if kind == "unit":
            ordered[label_path(child.label)] = True
        elif kind == "component":
            key = str(child.label)
            if key not in nested_paths:
                nested_paths[key] = walk_graph([child], kind_of, children_of, limit).units.keys()
            for unit_path in nested_paths[key]:
                ordered[unit_path] = True
    return ordered.keys()

def _kind_of(target):
    if UnitInfo in target:
        return "unit"
    if ComponentInfo in target:
        return "component"
    return None

def _children_of(component):
    return component[ComponentInfo].components.to_list()

def walk_hierarchy(components):
    """Walks the hierarchy below the `components` targets; fails on unit path clashes or overflow.

    Args:
        components: Component targets at the root of the hierarchy.

    Returns:
        struct(components, units): every component (the roots included) once, and the units by
        documentation path (see label_path).
    """
    walk = walk_graph(components, _kind_of, _children_of)
    if walk.conflicts:
        fail("; ".join(walk.conflicts))
    if walk.overflow:
        fail("component hierarchy exceeds {} components".format(MAX_COMPONENTS))
    return struct(components = walk.components, units = walk.units)

def hierarchy_unit_paths(component, nested_paths = None):
    """Returns the documentation paths of the units below the `component` target.

    `nested_paths` is the cache shared between calls (see `component_unit_paths`).
    """
    return component_unit_paths(component, _kind_of, _children_of, nested_paths = nested_paths)
