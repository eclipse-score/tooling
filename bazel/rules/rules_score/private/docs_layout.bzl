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
"""Directories of the doc tree of a dependable element, and links between its pages.

A *doc path* names a page relative to the root of that tree, without suffix.
"""

load("//bazel/rules/rules_score/private:label_path.bzl", "label_path")

TRACEABILITY_DIR = "traceability_report"
TEST_CASE_COVERAGE_DOC = TRACEABILITY_DIR + "/test_case_coverage"

_KIND_DIRS = {
    "architectural_design": "architectural_design",
    "assumed_system_requirements": "assumed_system_requirements",
    "assumptions_of_use": "assumptions_of_use",
    "checklists": "checklists",
    "component": "components",
    "component_requirements": "component_requirements",
    "dependability_analysis": "dependability_analysis",
    "failure_modes": "failure_modes",
    "feature_requirements": "feature_requirements",
    "glossary": "glossary",
    "safety_analysis": "dependability_analysis",
    "unit": "units",
    "unit_design": "unit_designs",
}

def doc_dir(kind, label):
    """Returns the directory of the element `label` of `kind`."""
    if kind not in _KIND_DIRS:
        fail("unknown documentation kind '{}'".format(kind))
    return _KIND_DIRS[kind] + "/" + label_path(label)

def doc_path(kind, label, page = "index"):
    """Returns the doc path of `page` of the element `label` of `kind`."""
    return doc_dir(kind, label) + "/" + page

def page_name(doc):
    """Returns the name of what the page `doc` documents: its file, or its directory if the file name is generic."""
    parts = doc.split("/")
    return parts[-2] if len(parts) > 1 and parts[-1] in ["index", "safety_analysis"] else parts[-1]

def relpath(from_doc, to_doc):
    """Returns the reference from one page to another.

    Args:
        from_doc: Doc path of the referencing page.
        to_doc: Doc path of the referenced page.

    Returns:
        Path of `to_doc` relative to the directory of `from_doc`.
    """
    from_dirs = from_doc.split("/")[:-1]
    to_parts = to_doc.split("/")
    common = 0
    for from_part, to_part in zip(from_dirs, to_parts[:-1]):
        if from_part != to_part:
            break
        common += 1
    return "/".join([".."] * (len(from_dirs) - common) + to_parts[common:])
