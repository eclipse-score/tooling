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
"""Assumptions of use of a dependable element: its own, the received and the forwarded ones."""

load("//bazel/rules/rules_score:providers.bzl", "AssumptionsOfUseInfo", "DependabilityAnalysisInfo", "ForwardedAoUInfo")
load("//bazel/rules/rules_score/private:collect.bzl", "unique_by_label")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "merge_lobster_files")

def own_aou_targets(ctx):
    """Returns the AoU targets the element owns: the measures of its safety analyses, deduplicated.

    Args:
        ctx: Rule context of the dependable element index.

    Returns:
        AoU targets owned by the element, deduplicated by label.
    """
    targets = []
    for da_target in ctx.attr.dependability_analysis:
        if DependabilityAnalysisInfo in da_target:
            targets.extend(da_target[DependabilityAnalysisInfo].aou_targets)
    return unique_by_label(targets)

def _received_aou_lobster(ctx):
    """Merges the AoUs forwarded by the dependencies; one item per tag, defining elements first.

    Returns:
        (lobster files, merge action outputs)
    """
    received_own = []
    received_chain = []
    for dep in ctx.attr.processed_deps:
        if ForwardedAoUInfo in dep:
            received_own.append(dep[ForwardedAoUInfo].own_aou_lobster)
            received_chain.append(dep[ForwardedAoUInfo].chain_forwarded_lobster)

    received_own_list = depset(transitive = received_own).to_list()
    received_own_set = {f: True for f in received_own_list}
    received_list = received_own_list + [
        f
        for f in depset(transitive = received_chain).to_list()
        if f not in received_own_set
    ]
    return merge_lobster_files(ctx, received_list, "{}/received_aous.lobster".format(ctx.label.name))

def _chain_forward(ctx, received_list):
    """Filters the received AoUs through `aou_forwarding`; returns (chain depset, markers list, files).

    The tool also runs without received AoUs, so entries naming a missing AoU fail the build.
    """
    chain_lobster = ctx.actions.declare_file(ctx.label.name + "/chain_forwarded_aous.lobster")
    markers = ctx.actions.declare_file(ctx.label.name + "/forwarded_aou_markers.lobster")
    args = ctx.actions.args()
    args.add("--yaml", ctx.file.aou_forwarding)
    args.add("--output", chain_lobster)
    args.add("--markers-output", markers)
    args.add("--input-lobster")
    args.add_all(received_list)
    ctx.actions.run(
        inputs = [ctx.file.aou_forwarding] + received_list,
        outputs = [chain_lobster, markers],
        executable = ctx.executable._aou_forwarding_tool,
        arguments = [args],
        progress_message = "Filtering chain-forwarded AoUs for %s" % ctx.label.name,
        mnemonic = "AoUForwarding",
    )
    return (depset([chain_lobster]), [markers], [chain_lobster, markers])

def collect_aous(ctx, own_targets):
    """Collects the AoU lobster files and runs the chain forwarding.

    Args:
        ctx: Rule context of the dependable element index.
        own_targets: Result of `own_aou_targets`.

    Returns:
        struct(files, own, own_list, received_list, chain_forwarded, markers): the generated
        files, the element's own AoU lobster (depset and list), the merged received AoU
        lobster files, the chain-forwarded lobster (depset) and the forwarding marker files.
    """
    own = depset(transitive = [target[AssumptionsOfUseInfo].aou_lobster for target in own_targets])
    received_list, files = _received_aou_lobster(ctx)
    files = list(files)

    chain_forwarded = depset()
    markers = []
    if ctx.file.aou_forwarding:
        chain_forwarded, markers, forwarding_files = _chain_forward(ctx, received_list)
        files.extend(forwarding_files)

    return struct(
        files = files,
        own = own,
        own_list = own.to_list(),
        received_list = received_list,
        chain_forwarded = chain_forwarded,
        markers = markers,
    )
