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
"""Checks the LOBSTER items the *_spn macros build from needs.json and their traces in the element report."""

import os
import unittest
from pathlib import Path

from lobster.common.errors import Message_Handler
from lobster.common.io import lobster_read
from lobster.common.items import Tracing_Status
from lobster.common.report import Report


def _items():
    items = {}
    for path in os.environ["LOBSTER_FILES"].split():
        if path.endswith(".lobster"):
            lobster_read(Message_Handler(), path, "requirements", items)
    return {item.tag.tag: item for item in items.values()}


def _report_items():
    report = Report()
    report.load_report(os.environ["DE_REPORT"])
    return {item.tag.tag: item for item in report.items.values()}


class RequirementsSpnOutputTest(unittest.TestCase):
    """LOBSTER items of the *_spn targets."""

    def setUp(self):
        """Load the items of all *_spn LOBSTER files."""
        self.items = _items()

    def test_each_kind_gets_its_trlc_record_type(self):
        """Each selected need becomes an item of its TRLC record kind."""
        # Excluded: feat_req__other__feature and comp_req__other__get (satisfied by another
        # feature/component), comp_req__bits__retired (invalid).
        kinds = {name: item.kind for name, item in self.items.items()}
        self.assertEqual(
            kinds,
            {
                "stkh_req__bits__fast_io": "AssumedSystemReq",
                "feat_req__bits__bitmanipulation": "FeatReq",
                "comp_req__bits__set": "CompReq",
            },
        )

    def test_requirements_trace_derived_from_only(self):
        """Only derived_from links become tracing targets."""
        refs = {name: sorted(str(ref) for ref in item.unresolved_references) for name, item in self.items.items()}
        self.assertEqual(refs["feat_req__bits__bitmanipulation"], ["req stkh_req__bits__fast_io@1"])
        self.assertEqual(refs["comp_req__bits__set"], ["req feat_req__bits__bitmanipulation@2"])

    def test_component_requirement_is_versioned_sphinx_needs_item(self):
        """Tags carry the need version; framework is Sphinx-Needs."""
        item = self.items["comp_req__bits__set"]
        self.assertEqual(str(item.tag), "req comp_req__bits__set@1")
        self.assertEqual(item.framework, "Sphinx-Needs")

    def test_component_requirement_preserves_text_status_and_source_location(self):
        item = self.items["comp_req__bits__set"]
        self.assertEqual(item.text, "The component shall set individual bits.")
        self.assertEqual(item.status, "valid")
        self.assertEqual(item.location.filename, "docs/requirements/index.rst")
        self.assertEqual(item.location.line, 33)


class DependableElementReportTest(unittest.TestCase):
    """Traces of the *_spn items in the dependable_element report."""

    def setUp(self):
        """Load the items of the element report."""
        self.items = _report_items()

    def test_feature_requirement_traces_to_assumed_system_requirement(self):
        """The feat_req resolves its derived_from link to the ASR."""
        feat = self.items["feat_req__bits__bitmanipulation"]
        self.assertEqual([str(ref) for ref in feat.ref_up], ["req stkh_req__bits__fast_io@1"])
        self.assertEqual(feat.messages, [])

    def test_assumed_system_requirement_is_covered(self):
        """The selected ASR is covered by the feat_req."""
        asr = self.items["stkh_req__bits__fast_io"]
        self.assertEqual(asr.tracing_status, Tracing_Status.OK, asr.messages)

    def test_development_fixture_reports_missing_unit_test(self):
        comp = self.items["comp_req__bits__set"]
        self.assertEqual(comp.tracing_status, Tracing_Status.PARTIAL, comp.messages)
        self.assertTrue(any("missing reference to Unit Test" in message for message in comp.messages))


class RequirementsSpnHtmlTest(unittest.TestCase):
    def test_need_image_is_staged_and_rendered(self):
        site = Path(os.environ["SPN_HTML_SITE"])
        images = [path for path in site.rglob("arch.svg")]
        self.assertTrue(images, f"arch.svg missing from Sphinx output under {site}")

        pages = [path for path in site.rglob("*.html")]
        self.assertTrue(any("arch.svg" in page.read_text(encoding="utf-8") for page in pages))


if __name__ == "__main__":
    unittest.main()
