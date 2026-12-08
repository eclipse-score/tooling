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
Component Requirements build rules for S-CORE projects.

Component requirements are derived from feature requirements and define the
specific requirements for a software component.
"""

load("//bazel/rules/rules_score/private:requirements.bzl", "score_requirements_test")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")

# ============================================================================
# Public Macro
# ============================================================================

def component_requirements(
        name,
        srcs,
        deps = [],
        spec = Label("//bazel/rules/rules_score/trlc/config:score_requirements_model"),
        lobster_config = Label("//bazel/rules/rules_score/lobster/config:component_requirement"),
        image_srcs = [],
        **kwargs):
    """Define component requirements following S-CORE process guidelines.

    Creates a test target providing ComponentRequirementsInfo, TrlcProviderInfo
    and SphinxSourcesInfo. ``bazel test`` runs ``trlc --verify`` and the version-pin check.

    Because this target emits TrlcProviderInfo, downstream targets can
    reference it directly in their ``deps`` without any intermediate
    trlc_requirements wrapper.

    Generated targets:

    - `<name>` is a test target providing `ComponentRequirementsInfo`, `TrlcProviderInfo`, and `SphinxSourcesInfo`; `bazel test` runs `trlc --verify` and the version-pin check.
    - `<name>_test` is a deprecated compatibility suite; use `<name>`. Removed in 4.0.0.

    Example:

    ```starlark
    component_requirements(name = "comp_req", srcs = ["component_requirements.trlc"], deps = [":features"])
    ```

    Args:
        name: {type}`str` The name of the target.
        srcs: {type}`list[label]` List of .trlc source files containing CompReq records as defined
            in the S-CORE requirements model. Targets generating .trlc files
            are accepted as well.
        deps: {type}`list[label]` Optional list of requirement targets (e.g. assumed_system_requirements,
            feature_requirements) whose TRLC records are needed for cross-reference
            parsing. Also list the assumptions_of_use target of an AoU
            received/forwarded from a dependable_element dependency here to
            resolve AoU references in `derived_from`
            (CompReqSourceId).
            These targets must provide TrlcProviderInfo.
        spec: {type}`label | list[label]` Additional TRLC specification target or list. The S-CORE
            requirements model is always included.
        lobster_config: {type}`label` Optional Lobster extraction config label. Defaults to the
            S-CORE component requirement config. Its conversion rules always
            include `derived_from` as a tracing target, including any AoU
            entries within it (resolved only at the dependable_element level,
            which has a "Received AoUs" level).
        image_srcs: {type}`list[label]` Image and diagram files staged next to the rendered requirements.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility`, `tags` and
            `maturity` (`"release"` (default) fails on version-pin findings; `"development"`
            reports them as warnings). `testonly` is deprecated and ignored; targets are
            always testonly. Removed in 4.0.0.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    score_requirements_test(
        name = name,
        srcs = srcs,
        req_kind = "component",
        deps = deps,
        lobster_config = lobster_config,
        spec = spec,
        image_srcs = image_srcs,
        **kwargs
    )
