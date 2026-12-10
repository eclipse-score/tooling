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
"""Architecture evidence of a dependable element: architecture.json, diagram inputs and links."""

load("//bazel/rules/rules_score:providers.bzl", "ArchitecturalDesignInfo", "ComponentInfo", "UnitInfo")
load("//bazel/rules/rules_score/private:architecture_aspect.bzl", "CurrentArchitectureProviderInfo")
load("//bazel/rules/rules_score/private:validation.bzl", "PROFILES")
load("//bazel/rules/rules_score/private:verbosity.bzl", "get_log_level")

def collect_architecture_components(ctx):
    """Collects the architecture entries of the element, its components and their units.

    Combines the `collect_current_architecture_aspect` results of the components with a
    top-level entry for the dependable element itself.

    Args:
        ctx: Rule context of the dependable element index.

    Returns:
        Dict mapping label strings to architecture entries.
    """
    all_components = {}
    for comp in ctx.attr.components:
        if CurrentArchitectureProviderInfo in comp:
            all_components.update(comp[CurrentArchitectureProviderInfo].components)

    de_components = [
        {"label": str(comp.label), "design_name": comp[ComponentInfo].design_name}
        for comp in ctx.attr.components
        if ComponentInfo in comp
    ]
    de_entry = {"design_name": ctx.attr.module_name}
    if de_components:
        de_entry["components"] = de_components

    all_components[str(ctx.label.same_package_label(ctx.attr.module_name))] = de_entry
    return all_components

def _validation_input_bundle(arch_json, diagram_fbs, link_diagrams, path = lambda f: f.path):
    return {
        "architecture": path(arch_json),
        "component_diagrams": [path(f) for f in diagram_fbs.static],
        "link_diagrams": [path(f) for f in link_diagrams],
        "sequence_diagrams": [path(f) for f in diagram_fbs.dynamic],
    }

def _collect_diagram_fbs(ctx, units):
    """Diagram FlatBuffers: `static`/`dynamic` views, other diagrams in `links`."""
    static = []
    dynamic = []
    links = []
    for ad in ctx.attr.architectural_design:
        if ArchitecturalDesignInfo in ad:
            info = ad[ArchitecturalDesignInfo]
            static.extend(info.static.to_list())
            dynamic.extend(info.dynamic.to_list())
            links.extend(info.public_api.to_list())
            links.extend(info.internal_api.to_list())
    for unit_target in units.values():
        info = unit_target[UnitInfo]
        links.extend(info.unit_design_static_fbs.to_list())
        links.extend(info.unit_design_dynamic_fbs.to_list())
    return struct(static = static, dynamic = dynamic, links = links)

def _run_diagram_links(ctx, arch_json, diagram_fbs):
    """Writes diagram_links.json; findings are reported by the verdict test."""
    prefix = ctx.label.name + "/diagram_links"
    links_inputs = ctx.actions.declare_file(prefix + "_inputs.json")
    links_json = ctx.actions.declare_file(prefix + ".json")
    ctx.actions.write(
        output = links_inputs,
        content = json.encode_indent(
            _validation_input_bundle(arch_json, diagram_fbs, diagram_fbs.links),
            indent = "  ",
        ),
    )

    args = ctx.actions.args()
    args.add("--profile", PROFILES.DEPENDABLE_ELEMENT)
    args.add("--inputs", links_inputs)
    args.add("--log-level", get_log_level(ctx))
    args.add("--links-output", links_json)
    args.add("--links-only")

    ctx.actions.run(
        inputs = [links_inputs, arch_json] + diagram_fbs.static + diagram_fbs.dynamic + diagram_fbs.links,
        outputs = [links_json],
        executable = ctx.executable._validation_cli,
        arguments = [args],
        progress_message = "Computing diagram links: {}".format(ctx.label.name),
        mnemonic = "DiagramLinks",
    )
    return links_json

def _write_validation_inputs(ctx, arch_json, diagram_fbs):
    """Writes the runfiles-relative validation inputs of the verdict test."""
    validation_inputs = ctx.actions.declare_file(ctx.label.name + "/validation_inputs.json")
    ctx.actions.write(
        output = validation_inputs,
        content = json.encode_indent(
            _validation_input_bundle(arch_json, diagram_fbs, [], path = lambda f: f.short_path),
            indent = "  ",
        ),
    )
    return validation_inputs

def architecture_evidence(ctx, units):
    """Writes architecture.json, the diagram links and the validation inputs of the verdict test.

    Args:
        ctx: Rule context of the dependable element index.
        units: Dict of the units of the element (see `walk_hierarchy`).

    Returns:
        struct(files, arch_json, diagram_fbs, validation_inputs): the files that belong into
        the rule outputs, architecture.json, the collected diagram FlatBuffers and
        validation_inputs.json.
    """
    arch_json = ctx.actions.declare_file(ctx.label.name + "/architecture.json")
    ctx.actions.write(
        output = arch_json,
        content = json.encode_indent({"components": collect_architecture_components(ctx)}, indent = "  "),
    )
    diagram_fbs = _collect_diagram_fbs(ctx, units)
    links_json = _run_diagram_links(ctx, arch_json, diagram_fbs)
    return struct(
        files = [links_json, arch_json],
        arch_json = arch_json,
        diagram_fbs = diagram_fbs,
        validation_inputs = _write_validation_inputs(ctx, arch_json, diagram_fbs),
    )
