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
Failure Modes build rule for S-CORE projects.

Holds the ``ScoreReq.FailureMode`` records of a safety analysis. The fault-tree
diagrams reference them as the top events of their trees (``fault_trees`` lists
the target in ``deps``); ``safety_analysis`` renders and traces them.
"""

load("//bazel/rules/rules_score/private:requirements.bzl", "score_requirements_test")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")

def failure_modes(
        name,
        srcs,
        deps = [],
        lobster_config = Label("//bazel/rules/rules_score/lobster/config:failuremodes_config"),
        testonly = None,
        **kwargs):
    """Define the failure modes of a safety analysis.

    Creates a test target providing FailureModesInfo, TrlcProviderInfo and
    SphinxSourcesInfo. ``bazel test`` runs ``trlc --verify`` and the version-pin check.

    Generated targets:

    - `<name>` is a test target providing `FailureModesInfo` and `TrlcProviderInfo`; `bazel test` runs `trlc --verify` and the version-pin check.
    - `<name>_test` is a deprecated compatibility suite; use `<name>`. Removed in 4.0.0.

    Example:

    ```starlark
    failure_modes(name = "failure_modes", srcs = ["failure_modes.trlc"])
    ```

    Args:
        name: {type}`str` The name of the target.
        srcs: {type}`list[label]` List of ``.trlc`` files containing ``ScoreReq.FailureMode`` records.
        deps: {type}`list[label]` Optional targets (providing TrlcProviderInfo) needed to parse the
            records. List the ``architectural_design`` target whose
            ``public_api.trlc`` the ``interface`` field references, and any
            other target whose records are referenced.
        lobster_config: {type}`label` Lobster YAML configuration for FailureMode traceability
            extraction. Defaults to the standard S-CORE failure mode config.
        testonly: {type}`bool | None` Deprecated and ignored; targets are always testonly. Removed in 4.0.0.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility`, `tags` and
            `maturity` (`"release"` (default) fails on version-pin findings; `"development"`
            reports them as warnings).
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    score_requirements_test(
        name = name,
        srcs = srcs,
        deps = deps,
        req_kind = "failure_mode",
        lobster_config = lobster_config,
        testonly = testonly,
        **kwargs
    )
