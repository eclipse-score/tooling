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
"""
Requirement macros reading Sphinx-Needs (``needs.json``) instead of TRLC.

The ``*_spn`` macros are the Sphinx-Needs counterparts of
``feature_requirements``, ``component_requirements`` and
``assumed_system_requirements``. They convert the needs with
``lobster_sphinx_needs`` and emit the same domain providers as the TRLC macros,
so ``component`` and ``dependable_element`` accept them. The needs are expected
to be validated by Sphinx-Needs (score_docs_as_code metamodel); no TRLC checks
run on them. They do not emit ``TrlcProviderInfo``, so they cannot be ``deps``
of TRLC requirement targets nor ``safety_measures`` of a ``safety_analysis``.
"""

load("@trlc//:trlc.bzl", "subrule_trlc_image_stage")
load(
    "//bazel/rules/rules_score:providers.bzl",
    "AssumedSystemRequirementsInfo",
    "ComponentRequirementsInfo",
    "FeatureRequirementsInfo",
    "SphinxNeedsInfo",
    "SphinxSourcesInfo",
)
load("//bazel/rules/rules_score/private:lobster_sphinx_needs.bzl", "subrule_lobster_sphinx_needs")
load("//bazel/rules/rules_score/private:requirement_sources.bzl", "assumed_system_srcs")
load("//bazel/rules/rules_score/private:requirements.bzl", "REQ_KIND_TITLES")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")

_NEED_TYPES = {
    "feature": "feat_req",
    "component": "comp_req",
    "assumed_system": "stkh_req",
}

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _requirements_spn_impl(ctx):
    needs_files = ctx.files.needs + [m[SphinxNeedsInfo].needs_json_file for m in ctx.attr.sphinx_modules]
    lobster_file, rst_file = subrule_lobster_sphinx_needs(
        needs_files,
        _NEED_TYPES[ctx.attr.req_kind],
        ctx.attr.satisfied_by,
        "{}.rst".format(ctx.attr.name),
        REQ_KIND_TITLES[ctx.attr.req_kind],
        ctx.attr.source_root,
    )
    lobster_depset = depset([lobster_file])

    if ctx.attr.req_kind == "feature":
        req_provider = FeatureRequirementsInfo(
            srcs = lobster_depset,
            assumed_system_srcs = assumed_system_srcs(ctx.attr.deps),
            name = ctx.label.name,
        )
    elif ctx.attr.req_kind == "component":
        req_provider = ComponentRequirementsInfo(srcs = lobster_depset, name = ctx.label.name)
    else:  # assumed_system
        req_provider = AssumedSystemRequirementsInfo(srcs = lobster_depset, name = ctx.label.name)

    image_outputs = subrule_trlc_image_stage(ctx.files.image_srcs)
    sphinx_srcs = depset([rst_file] + image_outputs)
    return [
        DefaultInfo(files = depset([lobster_file, rst_file])),
        req_provider,
        SphinxSourcesInfo(
            srcs = sphinx_srcs,
            deps = sphinx_srcs,
            aux_srcs = depset(),
        ),
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_score_requirements_spn_rule = rule(
    implementation = _requirements_spn_impl,
    doc = "Shared internal rule of the *_spn requirement macros (requirements from Sphinx-Needs).",
    attrs = {
        "needs": attr.label_list(
            allow_files = True,
            doc = "needs.json files or tree artifacts containing needs.json.",
        ),
        "sphinx_modules": attr.label_list(
            providers = [SphinxNeedsInfo],
            doc = "``sphinx_module`` targets whose own needs.json is converted as well.",
        ),
        "deps": attr.label_list(
            providers = [[AssumedSystemRequirementsInfo], [FeatureRequirementsInfo]],
            doc = "Assumed system or feature requirements; their ASR .lobster files stay reachable from feature requirements.",
        ),
        "req_kind": attr.string(
            values = _NEED_TYPES.keys(),
            mandatory = True,
            doc = "Kind of requirements; determines the need type and the emitted domain provider.",
        ),
        "satisfied_by": attr.string(
            doc = "Only convert needs whose satisfied_by link names this feature or component ID.",
        ),
        "source_root": attr.string(
            default = "docs",
            doc = "Source directory prefix added to exported docnames for traceability links.",
        ),
        "image_srcs": attr.label_list(
            allow_files = [".svg", ".png", ".puml"],
            default = [],
            doc = "Images and diagrams referenced by converted need descriptions.",
        ),
    },
    subrules = [subrule_lobster_sphinx_needs, subrule_trlc_image_stage],
)

# ============================================================================
# Public Macros
# ============================================================================

def _docs_bundle_needs_label(bundle):
    """Map a public docs/docs_bundle label to its local Needs export."""
    label = str(bundle)
    if label.startswith(":"):
        label = "//{}{}".format(native.package_name(), label)

    if not (label.startswith("//") or label.startswith("@")) or ":" not in label:
        fail("docs_bundles entries must be docs() or docs_bundle target labels, got %r" % label)

    package, target = label.rsplit(":", 1)
    if "__internal__" in target:
        fail("docs_bundles entries must name a public docs() or docs_bundle target, got %r" % label)
    if target == "docs":
        return package + ":needs_json"
    return package + ":" + target + ".__internal__.needs_local"

def _check_needs_sources(needs, sphinx_modules, docs_bundles):
    if not needs and not sphinx_modules and not docs_bundles:
        fail("needs, sphinx_modules or docs_bundles must name at least one source of needs")

def feature_requirements_spn(name, feat_id, needs = [], sphinx_modules = [], deps = [], docs_bundles = [], source_root = "docs", **kwargs):
    """Feature requirements from Sphinx-Needs; counterpart of ``feature_requirements``.

    Converts the ``feat_req`` needs whose ``satisfied_by`` link names ``feat_id``
    and provides FeatureRequirementsInfo and SphinxSourcesInfo.

    Args:
        name: {type}`str` The name of the target.
        feat_id: {type}`str` ID of the feature (``feat`` need) the requirements belong to.
        needs: {type}`list[label]` Labels of ``needs.json`` files or tree artifacts, e.g. ``//docs:needs_json``.
        sphinx_modules: {type}`list[label]` ``sphinx_module`` ``_needs`` targets whose needs are converted.
        deps: {type}`list[label]` ``assumed_system_requirements_spn`` targets the requirements derive from.
        docs_bundles: {type}`list[label]` Public ``docs()`` or ``docs_bundle`` targets whose local needs are converted.
        source_root: {type}`str` Source directory containing the exported docnames; defaults to ``docs``.
        **kwargs: {type}`dict` ``image_srcs`` (images and diagrams referenced by need descriptions) and common Bazel attributes (e.g. visibility, testonly).
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    if not feat_id:
        fail("feat_id must name the feature the requirements belong to")
    _check_needs_sources(needs, sphinx_modules, docs_bundles)
    _score_requirements_spn_rule(
        name = name,
        needs = needs + [_docs_bundle_needs_label(bundle) for bundle in docs_bundles],
        sphinx_modules = sphinx_modules,
        deps = deps,
        req_kind = "feature",
        satisfied_by = feat_id,
        source_root = source_root,
        **kwargs
    )

def component_requirements_spn(name, comp_id, needs = [], sphinx_modules = [], docs_bundles = [], source_root = "docs", **kwargs):
    """Component requirements from Sphinx-Needs; counterpart of ``component_requirements``.

    Converts the ``comp_req`` needs whose ``satisfied_by`` link names ``comp_id``
    and provides ComponentRequirementsInfo and SphinxSourcesInfo.

    Args:
        name: {type}`str` The name of the target.
        comp_id: {type}`str` ID of the component (``comp`` need) the requirements belong to.
        needs: {type}`list[label]` Labels of ``needs.json`` files or tree artifacts, e.g. ``//docs:needs_json``.
        sphinx_modules: {type}`list[label]` ``sphinx_module`` ``_needs`` targets whose needs are converted.
        docs_bundles: {type}`list[label]` Public ``docs()`` or ``docs_bundle`` targets whose local needs are converted.
        source_root: {type}`str` Source directory containing the exported docnames; defaults to ``docs``.
        **kwargs: {type}`dict` ``image_srcs`` (images and diagrams referenced by need descriptions) and common Bazel attributes (e.g. visibility, testonly).
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    if not comp_id:
        fail("comp_id must name the component the requirements belong to")
    _check_needs_sources(needs, sphinx_modules, docs_bundles)
    _score_requirements_spn_rule(
        name = name,
        needs = needs + [_docs_bundle_needs_label(bundle) for bundle in docs_bundles],
        sphinx_modules = sphinx_modules,
        req_kind = "component",
        satisfied_by = comp_id,
        source_root = source_root,
        **kwargs
    )

def assumed_system_requirements_spn(name, needs = [], sphinx_modules = [], docs_bundles = [], source_root = "docs", **kwargs):
    """Assumed system requirements from Sphinx-Needs; counterpart of ``assumed_system_requirements``.

    Converts ``stkh_req`` needs and provides AssumedSystemRequirementsInfo and
    SphinxSourcesInfo. Every converted need becomes an ASR that the dependable
    element must cover, so the needs must hold only the stakeholder requirements
    tailored to the element's repository. Needs imported from other projects
    (``is_external``) are skipped.

    Args:
        name: {type}`str` The name of the target.
        needs: {type}`list[label]` Labels of ``needs.json`` files or tree artifacts, e.g. ``//docs:needs_json``.
        sphinx_modules: {type}`list[label]` ``sphinx_module`` ``_needs`` targets whose needs are converted.
        docs_bundles: {type}`list[label]` Public ``docs()`` or ``docs_bundle`` targets whose local needs are converted.
        source_root: {type}`str` Source directory containing the exported docnames; defaults to ``docs``.
        **kwargs: {type}`dict` ``image_srcs`` (images and diagrams referenced by need descriptions) and common Bazel attributes (e.g. visibility, testonly).
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    _check_needs_sources(needs, sphinx_modules, docs_bundles)
    _score_requirements_spn_rule(
        name = name,
        needs = needs + [_docs_bundle_needs_label(bundle) for bundle in docs_bundles],
        sphinx_modules = sphinx_modules,
        req_kind = "assumed_system",
        source_root = source_root,
        **kwargs
    )
