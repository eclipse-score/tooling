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
"""Pure structural checks of a dependable element.

Each function returns finding messages; none of them fails or prints. The
dependable element writes them to a file that its verdict test reports.
"""

load(":certified_scope.bzl", "build_scope_index", "collect_scope_violations")

# Ascending stringency.
INTEGRITY_LEVELS = ["QM", "A", "B", "C", "D"]

_INTEGRITY_RANK = {level: rank for rank, level in enumerate(INTEGRITY_LEVELS)}

def integrity_violations(label, integrity_level, dependencies):
    """Returns findings for dependencies with a lower integrity level.

    Args:
        label: Label of the dependable element.
        integrity_level: Integrity level of the dependable element.
        dependencies: Iterable of structs with `label` and `integrity_level`.

    Returns:
        List of finding messages.
    """
    own_rank = _INTEGRITY_RANK[integrity_level]
    return [
        ("Integrity level violation: '{}' (level {}) depends on '{}' (level {}). " +
         "A dependable element must not depend on elements with a lower integrity level.").format(
            label,
            integrity_level,
            dependency.label,
            dependency.integrity_level,
        )
        for dependency in dependencies
        if _INTEGRITY_RANK[dependency.integrity_level] < own_rank
    ]

def maturity_violations(label, maturity, subjects):
    """Returns findings for development subjects inside a release dependable element.

    Args:
        label: Label of the dependable element.
        maturity: Maturity of the dependable element.
        subjects: Iterable of structs with `kind`, `label` and `maturity`.

    Returns:
        List of finding messages.
    """
    if maturity != "release":
        return []
    return [
        "{} '{}' has maturity = \"development\" inside release dependable element '{}'.".format(
            subject.kind.capitalize(),
            subject.label,
            label,
        )
        for subject in subjects
        if subject.maturity == "development"
    ]

def structural_findings(
        label,
        maturity,
        integrity_level,
        certified_scopes,
        unit_dependency_closures,
        integrity_dependencies,
        maturity_subjects):
    """Returns the structural findings of a dependable element.

    Args:
        label: Label of the dependable element.
        maturity: Maturity of the dependable element.
        integrity_level: Integrity level of the dependable element.
        certified_scopes: Certified scope labels of all contained units.
        unit_dependency_closures: Structs with `unit_label` and `dependencies`.
        integrity_dependencies: Structs with `label` and `integrity_level` of the dependable elements it depends on.
        maturity_subjects: Structs with `kind`, `label` and `maturity` of the contained work products.

    Returns:
        List of finding messages.
    """
    return (
        collect_scope_violations(build_scope_index(certified_scopes), unit_dependency_closures) +
        integrity_violations(label, integrity_level, integrity_dependencies) +
        maturity_violations(label, maturity, maturity_subjects)
    )
