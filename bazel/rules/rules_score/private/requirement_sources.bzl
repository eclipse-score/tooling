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
"""Collects requirement lobster and TRLC files from a rule's `requirements` targets."""

load("@trlc//:trlc.bzl", "TrlcProviderInfo")
load("//bazel/rules/rules_score:providers.bzl", "AssumedSystemRequirementsInfo", "ComponentRequirementsInfo", "FeatureRequirementsInfo")

def collect_requirement_sources(targets):
    """Splits the `.lobster` files of `targets` by requirement level.

    Feature requirements also contribute the assumed system requirements they derive from.

    Args:
        targets: Targets carrying requirement providers.

    Returns:
        struct(component, feature, assumed_system), each a list of depsets in target order.
    """
    component = []
    feature = []
    assumed_system = []
    for target in targets:
        if ComponentRequirementsInfo in target:
            component.append(target[ComponentRequirementsInfo].srcs)
        if FeatureRequirementsInfo in target:
            feature.append(target[FeatureRequirementsInfo].srcs)

            # Providers built without the field (older downstream rules) contribute none.
            assumed_system.append(getattr(target[FeatureRequirementsInfo], "assumed_system_srcs", depset()))
        if AssumedSystemRequirementsInfo in target:
            assumed_system.append(target[AssumedSystemRequirementsInfo].srcs)
    return struct(
        component = component,
        feature = feature,
        assumed_system = assumed_system,
    )

def collect_trlc_files(targets):
    """Returns the TRLC `spec`, `reqs` and `deps` depsets of every target providing `TrlcProviderInfo`.

    Args:
        targets: Targets to inspect.

    Returns:
        List containing each provider's `spec`, `reqs`, and `deps` depsets.
    """
    files = []
    for target in targets:
        if TrlcProviderInfo in target:
            info = target[TrlcProviderInfo]
            files.extend([info.spec, info.reqs, info.deps])
    return files

def assumed_system_srcs(deps):
    """Returns the `.lobster` files of the assumed system requirements reachable through `deps`."""
    return depset(transitive = [
        dep[AssumedSystemRequirementsInfo].srcs
        for dep in deps
        if AssumedSystemRequirementsInfo in dep
    ] + [
        dep[FeatureRequirementsInfo].assumed_system_srcs
        for dep in deps
        if FeatureRequirementsInfo in dep
    ])
