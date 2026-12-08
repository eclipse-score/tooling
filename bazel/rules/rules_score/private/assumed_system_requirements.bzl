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
Assumed System Requirements build rules for S-CORE projects.

Assumed System Requirements (ASR) are system-level requirements that represent
the assumptions a Safety Element out of Context (SEooC) makes about the system
it will be integrated into. Feature requirements are derived from them.
"""

load("//bazel/rules/rules_score/private:requirements.bzl", "score_requirements_test")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")

# ============================================================================
# Public Macro
# ============================================================================

def assumed_system_requirements(
        name,
        srcs,
        deps = [],
        spec = Label("//bazel/rules/rules_score/trlc/config:score_requirements_model"),
        lobster_config = Label("//bazel/rules/rules_score/lobster/config:assumed_system_requirement"),
        image_srcs = [],
        **kwargs):
    """Define Assumed System Requirements following S-CORE process guidelines.

    Creates a test target providing AssumedSystemRequirementsInfo,
    TrlcProviderInfo and SphinxSourcesInfo. ``bazel test`` runs ``trlc --verify`` and the version-pin check.

    Because this target emits TrlcProviderInfo, downstream requirement targets
    (e.g. feature_requirements) can reference it directly in their ``deps``
    without any intermediate trlc_requirements wrapper.

    Args:
        name: The name of the target.
        srcs: List of .trlc source files containing AssumedSystemReq records as
            defined in the S-CORE requirements model. Targets generating .trlc
            files are accepted as well.
        deps: Optional list of requirement targets whose TRLC records are needed
            for cross-reference parsing.  These targets must provide
            TrlcProviderInfo.  Typically empty for top-level system requirements.
        spec: TRLC specification target(s) providing RSL type definitions.
            Accepts a single label or a list of labels; all are merged into the
            spec passed to TRLC.  Defaults to the S-CORE requirements model
            (``@score_tooling//bazel/rules/rules_score/trlc/config:score_requirements_model``).
            Override this when using a custom requirements model.
        lobster_config: Optional Lobster extraction config label. Defaults to the
            S-CORE assumed system requirement config.
        testonly: Deprecated and ignored; targets are always testonly. Removed in 4.0.0.
        maturity: ``"release"`` (default) fails on version-pin findings;
            ``"development"`` reports them as warnings.
        visibility: Bazel visibility specification for the generated targets.

    Generated Targets:
        <name>: Test target providing AssumedSystemRequirementsInfo,
            TrlcProviderInfo and SphinxSourcesInfo.
        <name>_test: Deprecated compatibility suite; use ``<name>``. Removed in 4.0.0.

    Example:
        ```starlark
        assumed_system_requirements(
            name = "asr",
            srcs = ["assumed_system_requirements.trlc"],
        )

        feature_requirements(
            name = "feat_req",
            srcs = ["feature_requirements.trlc"],
            deps = [":asr"],
        )
        ```
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    score_requirements_test(
        name = name,
        srcs = srcs,
        req_kind = "assumed_system",
        deps = deps,
        lobster_config = lobster_config,
        spec = spec,
        image_srcs = image_srcs,
        **kwargs
    )
