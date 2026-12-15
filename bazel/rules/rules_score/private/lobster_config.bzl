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

"""
Utilities for Lobster inputs and tracing policies.

A tracing policy is a list of levels built with lobster_level(), which
build_lobster_report() writes as the LOBSTER YAML config.
"""

load("//bazel/rules/rules_score/private:verbosity.bzl", "get_log_level")

MERGE_LOBSTER_ITEMS_ATTR = {
    "_merge_lobster_items_tool": attr.label(
        default = Label("//bazel/rules/rules_score:merge_lobster_items"),
        executable = True,
        cfg = "exec",
        doc = "Tool merging lobster files, collapsing items defined by several of them.",
    ),
}

LOBSTER_RELOCATE_ATTR = {
    "_lobster_relocate_tool": attr.label(
        default = Label("//bazel/rules/rules_score:lobster_relocate"),
        executable = True,
        cfg = "exec",
        doc = "Tool pointing lobster items of generated TRLC at their diagram source.",
    ),
}

def merge_lobster_files(ctx, files, output_name, kind = "requirements"):
    """Merge lobster files so an item defined by several of them is kept once.

    Lobster rejects an item defined in two input files; this collapses identical
    definitions and fails the build on conflicting ones. The rule must declare
    ``MERGE_LOBSTER_ITEMS_ATTR`` and ``VERBOSITY_ATTR``.

    Args:
        ctx: Rule context.
        files: List of File objects; the first file defining a tag wins.
        output_name: Path of the merged file, relative to the package.
        kind: Kind of the items, "requirements" or "activity".

    Returns:
        Tuple ``(files, created)``: the files to use in place of *files* (the
        input list when it has at most one file), and the files this call
        created.
    """
    if len(files) <= 1:
        return files, []
    merged = ctx.actions.declare_file(output_name)
    args = ctx.actions.args()
    args.add("--output", merged)
    args.add("--kind", kind)
    args.add("--log-level", get_log_level(ctx))
    args.add("--input-lobster")
    args.add_all(files)
    ctx.actions.run(
        inputs = files,
        outputs = [merged],
        executable = ctx.executable._merge_lobster_items_tool,
        arguments = [args],
        progress_message = "Merging lobster items into %s" % merged.short_path,
        mnemonic = "MergeLobsterItems",
    )
    return [merged], [merged]

def relocate_lobster(ctx, lobster, generated, trlc_files, output_name, diagrams = []):
    """Point the items of a generated TRLC file at the diagram source they came from.

    ``lobster-trlc`` locates generated records in the generated file, which is
    absent outside the Bazel output tree. The rule must declare
    ``LOBSTER_RELOCATE_ATTR`` and ``VERBOSITY_ATTR``.

    Args:
        ctx: Rule context.
        lobster: The .lobster File ``lobster-trlc`` wrote for *generated*.
        generated: The generated TRLC File; its records carry ``diagram`` and ``line`` fields.
        trlc_files: Files ``lobster-trlc`` read for *generated*: the file itself, its model and imports.
        output_name: Path of the relocated file, relative to the package.
        diagrams: Files of the diagrams whose records name them by basename only.
            Locations are execroot-relative paths, like those of other lobster tools.

    Returns:
        The relocated .lobster File.
    """
    relocated = ctx.actions.declare_file(output_name)
    args = ctx.actions.args()
    args.add("--input", lobster)
    args.add("--output", relocated)
    args.add("--generated", generated.path)
    trlc_files = depset(trlc_files).to_list()
    args.add("--trlc")
    args.add_all(trlc_files)
    for diagram in diagrams:
        args.add("--source", "{}={}".format(diagram.basename, diagram.path))
    args.add("--log-level", get_log_level(ctx))
    ctx.actions.run(
        inputs = [lobster, generated] + trlc_files,
        outputs = [relocated],
        executable = ctx.executable._lobster_relocate_tool,
        arguments = [args],
        progress_message = "Relocating lobster items to %s" % relocated.short_path,
        mnemonic = "RelocateLobster",
    )
    return relocated

def unique_test_reports(test_results):
    """Collect the gtest XML reports of test results, one per test target.

    A test target may be attached to several units; its reports are identical,
    and lobster rejects the duplicate test items they would yield.

    Args:
        test_results: List of depsets of ``struct(test_label, xml)``.

    Returns:
        List of XML Files, the first report of each test target.
    """
    reports = []
    seen_labels = {}
    for result in depset(transitive = test_results).to_list():
        if result.test_label in seen_labels:
            continue
        seen_labels[result.test_label] = True
        reports.append(result.xml)
    return reports

def check_unique_test_labels(label, unit_test_results, integration_test_results):
    """Fails if a component test is also a unit test or a test of another component.

    lobster rejects the duplicate test items such reports would yield.

    Args:
        label: Label of the target performing the check, used in the message.
        unit_test_results: Depset of struct(test_label, xml) of unit tests.
        integration_test_results: Depset of struct(test_label, xml) of component tests.
    """
    unit_labels = {r.test_label: True for r in unit_test_results.to_list()}
    seen = {}
    for result in integration_test_results.to_list():
        if result.test_label in unit_labels:
            fail("{}: test {} is listed both as a unit test and as a component test.".format(label, result.test_label))
        if result.test_label in seen:
            fail("{}: test {} is listed as a test of more than one component.".format(label, result.test_label))
        seen[result.test_label] = True

def lobster_level(kind, name, files, trace_to = [], emit_empty = False, requires = []):
    """Returns one level of a LOBSTER tracing policy.

    A level without files is omitted by default: LOBSTER reports every item of a
    level it traces to as missing a reference. Callers must only name levels in
    `trace_to` and `requires` that are part of the same policy.

    Args:
        kind: "requirements", "implementation" or "activity".
        name: Level name.
        files: LOBSTER Files of the level.
        trace_to: Names of the levels this level traces to. Each of those needs
            coverage from every level tracing to it, unless it sets `requires`.
        emit_empty: Keep the level without files, so that LOBSTER reports the
            items of the `trace_to` levels as uncovered.
        requires: OR-groups of names of levels tracing to this one; one level of
            each group covers an item. Empty groups are dropped.

    Returns:
        struct(policy, files): the level as a dict of the LOBSTER YAML schema and
        the Files that are report inputs, or None if the level is omitted.
    """
    if not files and not emit_empty:
        return None
    level = {"name": name, "kind": kind}
    if files:
        level["source"] = [f.path for f in files]
    if trace_to:
        level["trace-to"] = trace_to
    or_groups = [group for group in requires if group]
    if or_groups:
        level["requires"] = or_groups
    return struct(policy = level, files = files)
