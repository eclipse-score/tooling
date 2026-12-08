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

"""Contract checks on the rendered rules_score documentation site.

Broken cross-references already fail the site build (`-W`); these tests only
cover behavior that the build cannot see.
"""

import os
from html.parser import HTMLParser
from pathlib import Path

from python.runfiles import runfiles

_EDIT_URL = "https://github.com/eclipse-score/tooling/edit/main/bazel/rules/rules_score/docs/"


def _site() -> Path:
    resolver = runfiles.Create()
    if resolver is None:
        raise RuntimeError("Bazel runfiles are unavailable")
    path = resolver.Rlocation(os.environ["RULES_SCORE_SITE"])
    if path is None:
        raise FileNotFoundError(os.environ["RULES_SCORE_SITE"])
    return Path(path)


class _Page(HTMLParser):
    def __init__(self, html: str) -> None:
        super().__init__()
        self.ids: set[str] = set()
        self.hrefs: set[str] = set()
        self.feed(html)

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:  # noqa: ARG002
        for key, value in attrs:
            if value is not None and key == "id":
                self.ids.add(value)
            elif value is not None and key == "href":
                self.hrefs.add(value)


def _page(relative: str) -> _Page:
    return _Page((_site() / f"{relative}.html").read_text(encoding="utf-8"))


def test_generated_api_renders_forwarded_attributes_examples_and_types() -> None:
    """Render forwarded macro attributes, example blocks and input types."""
    html = (_site() / "reference/api/rules_score.html").read_text(encoding="utf-8")
    page = _Page(html)
    for anchor in ("architectural_design.package", "unit.maturity", "unit.allow_parse_errors", "unit.testonly"):
        assert anchor in page.ids
    for name in ("architectural_design", "test_specification"):
        section = html.split(f'id="{name}"', 1)[1].split("</dl>", 1)[0]
        assert '<div class="highlight-starlark' in section
        assert "```" not in section

    for anchor in ("component.test_specs", "unit.test_specs"):
        field = html.split(f'id="{anchor}"', 1)[1].split("</li>", 1)[0]
        assert 'class="arg-type-span"' in field
        assert "&lt;label&gt;" in field
        assert "&lt;package&gt;" in field


def test_legacy_rule_index_anchors_link_to_generated_api() -> None:
    """Keep legacy rule anchors and links pointing to the generated API."""
    page = _page("reference/rule_reference")

    assert {
        "rule-reference",
        "documentation-rules",
        "artifact-rules",
        "structural-rules",
        "rule-sphinx-module",
        "rule-filter-execpath",
        "rule-assumed-system-req",
        "rule-feature-requirements",
        "rule-component-requirements",
        "rule-assumptions-of-use",
        "rule-requirements-spn",
        "requirements-from-sphinx-needs-spn",
        "rule-glossary",
        "rule-arch-design",
        "rule-architectural-design",
        "multiple-static-puml-files",
        "multiple-files-other-views",
        "multiple-files-in-the-other-views",
        "rule-unit-design",
        "rule-failure-modes",
        "rule-fault-trees",
        "rule-safety-analysis",
        "rule-dependability-analysis",
        "rule-test-specification",
        "rule-unit",
        "rule-component",
        "rule-dependable-element",
    } <= page.ids
    for name in (
        "architectural_design",
        "assumed_system_requirements",
        "assumed_system_requirements_spn",
        "assumptions_of_use",
        "component",
        "component_requirements",
        "component_requirements_spn",
        "dependability_analysis",
        "dependable_element",
        "failure_modes",
        "fault_trees",
        "feature_requirements",
        "feature_requirements_spn",
        "filter_execpath",
        "glossary",
        "safety_analysis",
        "sphinx_module",
        "test_specification",
        "unit",
        "unit_design",
    ):
        assert f"api/rules_score.html#{name}" in page.hrefs


def test_edit_links_only_target_original_docs_sources() -> None:
    """Offer edit links only for pages that exist as maintained source files."""
    for path in ("user_guide/documentation", "user_guide/architecture/static_design"):
        assert f"{_EDIT_URL}{path}.rst" in _page(path).hrefs

    for path in (
        "reference/api/rules_score",
        "reference/tools/plantuml_parser",
        "development/validator_specs/sequence_design",
    ):
        assert not any(href.startswith(_EDIT_URL) for href in _page(path).hrefs)
