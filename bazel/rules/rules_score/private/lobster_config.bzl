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
Utilities for filling out Lobster traceability report config templates.

Report configs are static .tpl files in tools/lobster/templates/; the only
dynamic part is the list of source file paths for each level.  Rules call
format_lobster_sources() to build the source-line block, then pass it as a
substitution value to ctx.actions.expand_template().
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

def relocate_lobster(ctx, lobster, generated, output_name, diagrams = []):
    """Point the items of a generated TRLC file at the diagram source they came from.

    ``lobster-trlc`` locates generated records in the generated file, which is
    absent outside the Bazel output tree. The rule must declare
    ``LOBSTER_RELOCATE_ATTR`` and ``VERBOSITY_ATTR``.

    Args:
        ctx: Rule context.
        lobster: The .lobster File ``lobster-trlc`` wrote for *generated*.
        generated: The generated TRLC File carrying ``// <diagram>:<line>`` comments.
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
    for diagram in diagrams:
        args.add("--source", "{}={}".format(diagram.basename, diagram.path))
    args.add("--log-level", get_log_level(ctx))
    ctx.actions.run(
        inputs = [lobster, generated],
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

def format_lobster_sources(files):
    """Format a list of File objects as lobster source lines.

    Args:
        files: List of File objects to include as sources.

    Returns:
        String containing one ``  source: "...";`` line per file, suitable
        for substituting into a lobster config template placeholder.
    """
    return "\n".join(['  source: "{}";'.format(f.path) for f in files])

def format_lobster_block(kind, name, files, trace_to = [], emit_empty = False, requires = []):
    """Build a complete, optional LOBSTER config block.

    By default returns "" (omitting the level entirely) when `files` is empty,
    instead of emitting an empty block. An empty level that other levels
    `trace to:` would make LOBSTER report every item at those other levels as
    missing a reference, so callers must only pass names in `trace_to` for
    levels that are themselves non-empty (i.e. also present in the same config).

    Set `emit_empty = True` to declare the level even when it has no sources.
    This keeps the level's `trace to:` policy edge active so that LOBSTER
    reports a "missing down reference" for every item at the target level that
    this (now source-less) level fails to cover — used in release mode to make
    a missing verification level (e.g. no unit tests, no root causes) fail the
    traceability check instead of silently disappearing from the policy.

    By default, when *multiple* levels each declare `trace to: <this level>`,
    LOBSTER requires ALL of them to independently cover every item here (an
    AND across sources) -- see the `requires` config directive in LOBSTER's
    documentation. Pass `requires` to relax this to an OR: each element is a
    list of level names, rendered as a single `requires: "A" or "B";` line
    (multiple elements become separate, independently-AND'd `requires:`
    lines). Only include level names that are themselves present (non-empty
    or emit_empty) in the same config, and that already declare a `trace to:`
    line pointing at this level (`requires` narrows an existing mandatory
    `trace to:` edge into an alternative, it does not create one).

    Args:
        kind: LOBSTER block kind, e.g. "requirements", "activity", "implementation".
        name: Level name, used as the quoted block header.
        files: List of File objects to include as sources; the block is
            omitted entirely (returns "") when this list is empty, unless
            `emit_empty` is True.
        trace_to: List of level names this level traces to. Only include
            names of levels that are themselves present (non-empty) in the
            same config.
        emit_empty: When True, emit the block header and `trace to:` lines even
            if `files` is empty (no `source:` lines are produced). Defaults to
            False.
        requires: List of OR-groups (each a list of level names) that jointly
            replace the default AND-of-sources coverage check for this level
            with "any one of these is sufficient". Defaults to [] (no
            override; the default AND-of-sources behaviour applies).

    Returns:
        The full block text (kind, header, sources, trace-to lines), or ""
        when `files` is empty and `emit_empty` is False.
    """
    if not files and not emit_empty:
        return ""
    trace_lines = "".join(['  trace to: "{}";\n'.format(t) for t in trace_to])
    requires_lines = "".join([
        "  requires: {};\n".format(" or ".join(['"{}"'.format(n) for n in group]))
        for group in requires
        if group
    ])
    return '{kind} "{name}" {{\n{sources}\n{trace}{requires}}}'.format(
        kind = kind,
        name = name,
        sources = format_lobster_sources(files),
        trace = trace_lines,
        requires = requires_lines,
    )
