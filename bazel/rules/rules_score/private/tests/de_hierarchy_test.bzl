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

"""TL1 tests of the hierarchy traversal in de_hierarchy.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:de_hierarchy.bzl", "component_unit_paths", "walk_graph")

def _node(kind, name, package = "pkg"):
    return struct(kind = kind, label = struct(repo_name = "", package = package, name = name))

def _comp(name):
    return _node("component", name)

def _unit(name, package = "pkg"):
    return _node("unit", name, package)

def _kind_of(node):
    return node.kind

def _names(nodes):
    return [node.label.name for node in nodes]

def _walk(roots, graph, limit = 1000):
    return walk_graph(roots, _kind_of, lambda component: graph[component.label.name], limit)

def _paths(roots, graph):
    return [component_unit_paths(root, _kind_of, lambda component: graph[component.label.name]) for root in roots]

def de_hierarchy_test_suite(name):
    """Defines loading-phase tests for the hierarchy walk.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    shared = _comp("shared")
    left = _comp("left")
    right = _comp("right")
    root = _comp("root")
    graph = {
        "root": [_unit("u1"), left, right],
        "left": [_unit("u2"), shared],
        "right": [shared, _unit("u3")],
        "shared": [_unit("u4")],
    }
    walk = _walk([root], graph)
    loadingtest.equals(env, "walk_components_breadth_first_once", ["root", "left", "right", "shared"], _names(walk.components))
    loadingtest.equals(
        env,
        "walk_units_in_visiting_order",
        ["_main/pkg/u1", "_main/pkg/u2", "_main/pkg/u3", "_main/pkg/u4"],
        walk.units.keys(),
    )
    loadingtest.equals(env, "walk_no_conflicts", [], walk.conflicts)
    loadingtest.equals(env, "walk_no_overflow", False, walk.overflow)

    loadingtest.equals(
        env,
        "walk_duplicate_roots_visited_once",
        ["root", "left", "right", "shared"],
        _names(_walk([root, root], graph).components),
    )
    loadingtest.equals(env, "walk_unit_roots_ignored", [], _names(_walk([_unit("u1")], graph).components))
    loadingtest.equals(env, "walk_no_roots", [], _walk([], graph).components)

    cyclic = {"a": [_comp("b")], "b": [_comp("a"), _unit("u1")]}
    loadingtest.equals(env, "walk_cycle_terminates", ["a", "b"], _names(_walk([_comp("a")], cyclic).components))

    same_unit = {"root": [left, right], "left": [_unit("u1")], "right": [_unit("u1")]}
    loadingtest.equals(env, "walk_same_unit_twice_is_no_conflict", [], _walk([root], same_unit).conflicts)

    clash = {"root": [_unit("c", "a/b"), _unit("b/c", "a")]}
    clash_walk = _walk([root], clash)
    loadingtest.equals(env, "walk_clash_keeps_first", ["_main/a/b/c"], clash_walk.units.keys())
    loadingtest.equals(env, "walk_clash_message_count", 1, len(clash_walk.conflicts))
    loadingtest.equals(
        env,
        "walk_clash_message_names_path",
        True,
        "share the doc path '_main/a/b/c'; rename one of them" in clash_walk.conflicts[0],
    )

    chain = {"c1": [_comp("c2")], "c2": [_comp("c3")], "c3": [_comp("c4")], "c4": []}
    loadingtest.equals(env, "walk_limit_exact_is_accepted", False, _walk([_comp("c1")], chain, limit = 4).overflow)
    loadingtest.equals(env, "walk_limit_exceeded_overflows", True, _walk([_comp("c1")], chain, limit = 3).overflow)

    loadingtest.equals(
        env,
        "unit_paths_nested_at_declared_position",
        [["_main/pkg/ua", "_main/pkg/ub", "_main/pkg/uc"]],
        _paths([_comp("top")], {"top": [_unit("ua"), _comp("nested"), _unit("uc")], "nested": [_unit("ub")]}),
    )
    loadingtest.equals(
        env,
        "unit_paths_deduplicated_stably",
        [["_main/pkg/u1", "_main/pkg/u2"]],
        _paths([_comp("top")], {"top": [_unit("u1"), _comp("n1"), _comp("n2")], "n1": [_unit("u2"), _unit("u1")], "n2": [_unit("u2")]}),
    )
    loadingtest.equals(env, "unit_paths_empty_component", [[]], _paths([_comp("top")], {"top": []}))

    shared_graph = {"top": [_unit("ua"), _comp("n")], "other": [_comp("n"), _unit("uc")], "n": [_unit("ub")]}
    nested_paths = {}
    loadingtest.equals(
        env,
        "unit_paths_shared_cache_same_result",
        _paths([_comp("top"), _comp("other")], shared_graph),
        [
            component_unit_paths(top, _kind_of, lambda component: shared_graph[component.label.name], nested_paths = nested_paths)
            for top in [_comp("top"), _comp("other")]
        ],
    )
    loadingtest.equals(env, "unit_paths_shared_cache_walks_nested_once", 1, len(nested_paths))
