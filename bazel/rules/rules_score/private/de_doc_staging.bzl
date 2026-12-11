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
"""Documentation sources of a dependable element: the subtrees of its work products, by section."""

load("//bazel/rules/rules_score:providers.bzl", "ArchitecturalDesignInfo", "AssumedSystemRequirementsInfo", "FeatureRequirementsInfo", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "docs_of", "fileset_dests", "page_of", "stage_docs")
load("//bazel/rules/rules_score/private:views.bzl", "ARCH_VIEWS")

def _entries(infos):
    return [entry for info in infos for entry in info.entries]

def _views_of(target, info):
    """Returns the dict from the entry of each view root index of `target` to its view."""
    if ArchitecturalDesignInfo not in target:
        return {}
    dests = {
        file: dest
        for fileset in info.files.to_list()
        for dest, file in fileset_dests(fileset)
    }
    return {
        page_of(dests[root_index]): view_name
        for view_name, root_index in target[ArchitecturalDesignInfo].view_root_indexes.items()
        if root_index in dests
    }

def stage_dependable_element(ctx, aou_targets):
    """Stages the documentation sources of every section of a dependable element.

    Fails when two files claim one path.

    Args:
        ctx: Rule context of the dependable element index.
        aou_targets: The assumptions-of-use targets the element owns.

    Returns:
        struct(files, dependability_analysis, checklists, glossary, assumptions_of_use,
        feature_requirements, assumed_system_requirements, components, architecture_by_view,
        architecture_other, design_names): the staged files, the toctree entries of each
        section, and the target name of each architecture view page.
    """
    sections = {
        "assumptions_of_use": [docs_of("assumptions_of_use", t) for t in aou_targets],
        "checklists": [docs_of("checklists", t) for t in ctx.attr.checklists],
        "components": [docs_of("component", t) for t in ctx.attr.components if SphinxSourcesInfo in t],
        "dependability_analysis": [docs_of("dependability_analysis", t) for t in ctx.attr.dependability_analysis],
        "glossary": [docs_of("glossary", t) for t in ctx.attr.glossary],
    }
    for kind, provider in [
        ("assumed_system_requirements", AssumedSystemRequirementsInfo),
        ("feature_requirements", FeatureRequirementsInfo),
    ]:
        sections[kind] = [docs_of(kind, t) for t in ctx.attr.requirements if provider in t]

    designs = [(t, docs_of("architectural_design", t)) for t in ctx.attr.architectural_design]

    files = stage_docs(
        ctx,
        [info for infos in sections.values() for info in infos] +
        [info for _, info in designs],
    )

    architecture_by_view = {view_name: [] for view_name, _ in ARCH_VIEWS}
    architecture_other = []
    design_names = {}
    for target, info in designs:
        views = _views_of(target, info)
        for entry in info.entries:
            if entry in views:
                design_names[entry] = target.label.name
            architecture_by_view.get(views.get(entry), architecture_other).append(entry)

    return struct(
        files = files,
        dependability_analysis = _entries(sections["dependability_analysis"]),
        checklists = _entries(sections["checklists"]),
        glossary = _entries(sections["glossary"]),
        assumptions_of_use = _entries(sections["assumptions_of_use"]),
        feature_requirements = _entries(sections["feature_requirements"]),
        assumed_system_requirements = _entries(sections["assumed_system_requirements"]),
        architecture_by_view = architecture_by_view,
        components = _entries(sections["components"]),
        architecture_other = architecture_other,
        design_names = design_names,
    )
