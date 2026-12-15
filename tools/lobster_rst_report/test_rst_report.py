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

import os
import subprocess
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

from lobster.common.items import Activity, Requirement, Tracing_Status, Tracing_Tag
from lobster.common.location import File_Reference
from lobster_rst_report._helpers import ItemNaming, PolicyDiagramBuilder, RstUtils, TracingClassifier
from lobster_rst_report._renderers import ItemCardBuilder
from lobster_rst_report.rst_report import write_rst, write_rst_pages

_LIST_TABLE = """.. list-table::
   :header-rows: 1

   * - A
     - B
   * - 1
     - 2"""


def _requirement(framework: str, text: str) -> Requirement:
    return Requirement(
        tag=Tracing_Tag("req", "pkg.Name"),
        location=File_Reference("a.trlc", 1),
        framework=framework,
        kind="Requirement",
        name="pkg.Name",
        text=text,
    )


def _activity(framework: str, text: str) -> Activity:
    return Activity(
        tag=Tracing_Tag("test", "t"),
        location=File_Reference("t.cc", 1),
        framework=framework,
        kind="test",
        text=text,
    )


def _card(item) -> str:
    return "\n".join(ItemCardBuilder(item, SimpleNamespace(items={})).build())


class DescriptionTest(unittest.TestCase):
    def test_trlc_text_is_emitted_as_authored_rst(self):
        item = _requirement("TRLC", _LIST_TABLE)
        self.assertEqual(RstUtils.description(item), _LIST_TABLE.splitlines())

    def test_trlc_list_table_survives_in_card(self):
        card = _card(_requirement("TRLC", _LIST_TABLE))
        self.assertIn("      * - A", card)
        self.assertNotIn("\\*", card)

    def test_non_trlc_requirement_text_is_plain(self):
        item = _requirement("codebeamer", "- item_\n.. note:: x\n\n  *args")
        self.assertEqual(
            RstUtils.description(item),
            ["| - item\\_", "| .. note:: x", "|", "|   \\*args"],
        )

    def test_unknown_activity_text_is_plain(self):
        item = _activity("pytest", ":ref:`x` and a_b")
        self.assertEqual(RstUtils.description(item), ["| :ref:\\`x\\` and a\\_b"])

    def test_gtest_properties_become_field_list(self):
        item = _activity("GoogleTest", ":Given: a *ptr\n:When: get_x is called\n  on two lines\n:Then:")
        self.assertEqual(
            RstUtils.description(item),
            [":Given: \\ a \\*ptr", ":When:", "   | get\\_x is called", "   | on two lines", ":Then:"],
        )

    def test_gtest_text_before_first_property_is_plain(self):
        item = _activity("GoogleTest", "- note\n:Given: g")
        self.assertEqual(RstUtils.description(item), ["| - note", "", ":Given: \\ g"])

    def test_field_values_cannot_start_block_markup(self):
        for value in ("1. first", "- dash", ".. comment", "#. auto", ">>> x", "====="):
            line = RstUtils.description(_activity("GoogleTest", f":Given: {value}"))[0]
            self.assertTrue(line.startswith(":Given: \\ "), line)
        self.assertEqual(
            RstUtils.description(_activity("GoogleTest", ":Then: result is::")), [":Then: \\ result is:\\:"]
        )

    def test_test_case_coverage_text_becomes_test_case_blocks(self):
        text = ":Test case: S:A_b\n:Given: g\n:Then: t_\n:Test case: S:B\n:Test goal: goal\n   more"
        self.assertEqual(
            RstUtils.description(_activity("test_case_coverage", text)),
            [
                "**S:A\\_b**",
                "",
                ":Given: \\ g",
                ":Then: \\ t\\_",
                "",
                ".. raw:: html",
                "",
                "   <hr>",
                "",
                "**S:B**",
                "",
                ":Test goal:",
                "   | goal",
                "   | more",
            ],
        )

    def test_test_case_coverage_steps_become_table(self):
        text = ":Test case: S:A\n:Test goal: g\n:Step 1 action: - a_b\n   c\n:Step 1 expected: *x*\n:Step 2 precondition: p"
        self.assertEqual(
            RstUtils.description(_activity("test_case_coverage", text)),
            [
                "**S:A**",
                "",
                ":Test goal: \\ g",
                "",
                ".. list-table:: Test steps",
                "   :header-rows: 1",
                "",
                "   * - #",
                "     - Precondition",
                "     - Action",
                "     - Expected",
                "   * - 1",
                "     -",
                "     - \\ - a\\_b c",
                "     - \\ \\*x\\*",
                "   * - 2",
                "     - \\ p",
                "     -",
                "     -",
            ],
        )

    def test_test_case_coverage_blank_lines_between_blocks(self):
        text = "note\n:Given: g\n:Test case: \n:Then: t"
        self.assertEqual(
            RstUtils.description(_activity("test_case_coverage", text)),
            ["| note", "", ":Given: \\ g", "", ":Then: \\ t"],
        )


class CardStyleTest(unittest.TestCase):
    def test_title_colour_comes_with_its_matching_text_class(self):
        expected = {
            "OK": "success",
            "JUSTIFIED": "success",
            "PARTIAL": "warning",
            "MISSING": "danger",
            "ERROR": "danger",
            "UNKNOWN": "secondary",
        }
        for status, color in expected.items():
            self.assertEqual(TracingClassifier.card_header_class(status), f"sd-bg-{color} sd-bg-text-{color}", status)

    def test_every_tracing_status_has_a_colour(self):
        for status in Tracing_Status:
            self.assertIn(status.name, TracingClassifier.STATUS_COLORS)

    def test_dropdown_carries_status_hooks_for_themes(self):
        item = _requirement("TRLC", "x")
        item.tracing_status = Tracing_Status.MISSING
        card = _card(item)
        self.assertIn("   :class-container: lobster-item lobster-status-missing", card)
        self.assertIn("   :class-title: sd-bg-danger sd-bg-text-danger", card)
        self.assertNotIn("sd-text-white", card)


class UnresolvedReferenceTest(unittest.TestCase):
    def test_unresolved_key_uses_literal_role(self):
        item = _requirement("TRLC", "x")
        item.ref_down = [Tracing_Tag("req", "A_B")]
        self.assertIn(":literal:`req A\\_B` (unresolved)", _card(item))


class SourceLinkTest(unittest.TestCase):
    def test_file_reference_without_source_root_is_plain_text(self):
        self.assertEqual(ItemNaming.location_link(File_Reference("pkg/a.cc", 3)), "pkg/a.cc:3")

    def test_file_reference_with_source_root_is_a_link(self):
        self.assertEqual(
            ItemNaming.location_link(File_Reference("pkg/a.cc", 3), "https://host/blob/main/"),
            "`pkg/a.cc:3 <https://host/blob/main/pkg/a.cc#L3>`__",
        )


class HeadingTest(unittest.TestCase):
    def test_heading_text_is_escaped_and_underline_matches(self):
        self.assertEqual(RstUtils.heading("my_level_", "-"), ["my\\_level\\_", "-" * 11])

    def test_overline(self):
        self.assertEqual(RstUtils.heading("T", "#", overline=True), ["#", "T", "#"])


def _policy_report(policy=None):
    """Build a report from ``{level: (kind, traces)}``; default is a two-level chain."""
    policy = policy or {
        "System Requirements": ("requirements", []),
        "Unit Test": ("activity", ["System Requirements"]),
    }
    return SimpleNamespace(
        config={n: SimpleNamespace(name=n, kind=kind, traces=traces) for n, (kind, traces) in policy.items()},
        coverage={n: SimpleNamespace(items=2, ok=1, coverage=50.0) for n in policy},
        items={},
    )


class PolicyDiagramTest(unittest.TestCase):
    def test_diagram_is_inline_svg_without_graphviz(self):
        text = "\n".join(PolicyDiagramBuilder.build(_policy_report(), lambda n: "#" + n))
        self.assertIn(".. raw:: html", text)
        self.assertIn("<svg", text)
        self.assertNotIn("graphviz", text)
        self.assertNotIn("digraph", text)

    def test_diagram_is_wrapped_for_themes(self):
        text = "\n".join(PolicyDiagramBuilder.build(_policy_report(), lambda n: "#" + n))
        self.assertIn('<div class="lobster-policy"', text)

    def test_nodes_link_to_their_level(self):
        text = "\n".join(PolicyDiagramBuilder.build(_policy_report(), lambda n: f"{n.split()[0]}.html"))
        self.assertIn('href="System.html"', text)
        self.assertIn('href="Unit.html"', text)

    def test_connected_levels_share_one_diagram(self):
        self.assertEqual(PolicyDiagramBuilder.chains(_policy_report()), [["System Requirements", "Unit Test"]])

    def test_unrelated_chains_get_their_own_diagram_and_lone_levels_share_one(self):
        report = _policy_report(
            {
                "ASR": ("requirements", []),
                "API": ("requirements", []),
                "Failure Modes": ("requirements", ["API"]),
                "Feature": ("requirements", ["ASR"]),
                "Component": ("requirements", ["Feature", "ASR"]),
                "Lone A": ("activity", []),
                "Lone B": ("activity", []),
            }
        )
        self.assertEqual(
            PolicyDiagramBuilder.chains(report),
            [["ASR", "Feature", "Component"], ["API", "Failure Modes"], ["Lone A", "Lone B"]],
        )
        text = "\n".join(PolicyDiagramBuilder.build(report, lambda n: "#" + n))
        self.assertEqual(text.count("<svg"), 3)

    def test_trace_to_an_unknown_level_does_not_break_the_diagram(self):
        report = _policy_report({"A": ("requirements", ["Missing"])})
        self.assertEqual(PolicyDiagramBuilder.chains(report), [["A"]])

    def test_single_page_links_hit_the_level_section_ids(self):
        rst = write_rst(_policy_report())
        self.assertIn('href="#lobster-level-system-requirements"', rst)
        self.assertIn(".. _lobster-level-system-requirements:", rst)

    def test_anchor_is_the_id_docutils_gives_the_label(self):
        from docutils.core import publish_doctree

        name = "Prüfungen & Maße"
        doctree = publish_doctree(f".. _{ItemNaming.level_label(name)}:\n\nTitle\n=====\n\nText.\n")
        ids = [i for node in doctree.findall() if hasattr(node, "get") for i in node.get("ids", [])]
        self.assertIn(ItemNaming.level_anchor(name), ids)


class HermeticOutputTest(unittest.TestCase):
    def test_header_has_no_time_or_commit(self):
        for rst in (write_rst(_policy_report()), write_rst_pages(_policy_report())["index.rst"]):
            self.assertNotIn("Generated", rst)
            self.assertNotIn("UTC", rst)
            self.assertNotIn("commit", rst.lower())

    def test_output_does_not_depend_on_the_process(self):
        script = (
            "import sys\n"
            "from lobster_rst_report.rst_report import write_rst, write_rst_pages\n"
            "from test_rst_report import _policy_report\n"
            "pages = write_rst_pages(_policy_report())\n"
            "sys.stdout.write(write_rst(_policy_report()) + ''.join(k + v for k, v in sorted(pages.items())))\n"
        )
        outputs = set()
        for seed in ("1", "2", "3"):
            env = {
                **os.environ,
                "PYTHONHASHSEED": seed,
                "TZ": "Pacific/Auckland",
                "PYTHONPATH": os.pathsep.join([str(Path(__file__).parent), *sys.path]),
            }
            result = subprocess.run([sys.executable, "-c", script], env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            outputs.add(result.stdout)
        self.assertEqual(len(outputs), 1)


if __name__ == "__main__":
    unittest.main()
