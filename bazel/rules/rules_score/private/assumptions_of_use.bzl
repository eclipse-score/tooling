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
Assumptions of Use build rules for S-CORE projects.

This module provides a macro for defining Assumptions of Use (AoU) following
S-CORE process guidelines. Assumptions of Use define the safety-relevant
operating conditions and constraints for a Safety Element out of Context (SEooC).

Implemented as the "aou" kind of the shared score_requirements_test (see
requirements.bzl), so raw .trlc files, targets generating them, and
existing TrlcProviderInfo-emitting targets (e.g.
trlc_requirements) may all be passed as srcs, matching the conventions of
feature_requirements, component_requirements, and assumed_system_requirements.

Traceability to feature/assumed-system requirements is established at the
dependable_element level (via its own `requirements` attribute), not here.
The root causes an AoU addresses are listed by a `RootCauseAssessment`
record of a `safety_analysis`, not by the AoU itself.
"""

load("//bazel/rules/rules_score/private:requirements.bzl", "score_requirements_test")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")

# ============================================================================
# Public Macro
# ============================================================================

def assumptions_of_use(
        name,
        srcs,
        deps = [],
        lobster_config = Label("//bazel/rules/rules_score/lobster/config:aou_config"),
        **kwargs):
    """Define Assumptions of Use following S-CORE process guidelines.

    Assumptions of Use (AoU) define the safety-relevant operating conditions
    and constraints for a Safety Element out of Context (SEooC). They specify
    the conditions under which the component is expected to operate safely
    and the responsibilities of the integrator.

    Generated targets:

    - `<name>` is a test target providing `AssumptionsOfUseInfo`; `bazel test` runs `trlc --verify` and the version-pin check.
    - `<name>_test` is a deprecated compatibility suite; use `<name>`. Removed in 4.0.0.

    Example:

    ```starlark
    assumptions_of_use(name = "aou", srcs = ["assumptions_of_use.trlc"])
    ```

    Args:
        name: {type}`str` The name of the assumptions of use target. Used as the base
            name for all generated targets.
        srcs: {type}`list[label]` List of TRLC/label sources defining the Assumptions of Use.
            Accepts raw ``.trlc`` files, targets generating them, and/or labels to
            existing targets that already provide TrlcProviderInfo (e.g.
            ``trlc_requirements`` targets).
        deps: {type}`list[label]` Optional list of requirement targets (providing TrlcProviderInfo)
            needed for cross-reference parsing. Other `assumptions_of_use`
            targets are rejected: their AoUs would be extracted as own AoUs.
        lobster_config: {type}`label` Lobster YAML configuration for AoU traceability
            extraction. Defaults to the standard S-CORE AoU config.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility`, `tags` and
            `maturity` (`"release"` (default) fails on version-pin findings; `"development"`
            reports them as warnings). `testonly` is deprecated and ignored; targets are
            always testonly. Removed in 4.0.0.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    score_requirements_test(
        name = name,
        srcs = srcs,
        req_kind = "aou",
        deps = deps,
        lobster_config = lobster_config,
        **kwargs
    )
