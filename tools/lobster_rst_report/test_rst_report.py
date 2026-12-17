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

import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

from lobster.common.items import Activity, Requirement, Tracing_Status, Tracing_Tag
from lobster.common.location import File_Reference, Void_Reference
from lobster_rst_report._helpers import ItemNaming, PolicyDiagramBuilder, RstUtils, TracingClassifier
from lobster_rst_report._renderers import (
    CoverageGridBuilder,
    IssuesListBuilder,
    ItemCardBuilder,
    LevelSectionBuilder,
    LevelSummaryBuilder,
    SummaryGridBuilder,
    resolve_item_anchors,
)
from lobster_rst_report.rst_report import stamped_source_root, write_rst, write_rst_pages
from sphinx.application import Sphinx
from sphinx.util.docutils import docutils_namespace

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


def _card(item, report=None) -> str:
    return "\n".join(ItemCardBuilder(item, report or SimpleNamespace(items={}, config={})).build())


def _item(level, name, status=Tracing_Status.OK, messages=(), line=1, framework="TRLC", kind="Requirement"):
    item = Requirement(
        tag=Tracing_Tag("req", name),
        location=File_Reference("a.trlc", line),
        framework=framework,
        kind=kind,
        name=name,
        text="text",
    )
    item.set_level(level)
    item.tracing_status = status
    item.messages = list(messages)
    return item


def _report(*items, levels=("System Requirements", "Unit Test")):
    """Build a report whose levels are *levels* (in order) and whose items are *items*."""
    coverage = {
        name: SimpleNamespace(
            items=sum(1 for it in items if it.level == name),
            ok=sum(1 for it in items if it.level == name and TracingClassifier.is_ok(it)),
            coverage=0.0,
        )
        for name in levels
    }
    for data in coverage.values():
        data.coverage = 100.0 * data.ok / data.items if data.items else 0.0
    return SimpleNamespace(
        config={n: SimpleNamespace(name=n, kind="requirements", traces=[]) for n in levels},
        coverage=coverage,
        items={it.tag.key(): it for it in items},
    )


def _level_ref(name):
    return f":doc:`{name}`"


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
        self.assertIn("* :bdg-warning-line:`Unresolved` :literal:`req A\\_B`", _card(item))


class SourceLinkTest(unittest.TestCase):
    def test_file_reference_without_source_root_is_a_literal(self):
        self.assertEqual(ItemNaming.location_link(File_Reference("pkg/a.cc", 3)), "``pkg/a.cc:3``")

    def test_file_reference_with_source_root_is_a_link(self):
        self.assertEqual(
            ItemNaming.location_link(File_Reference("pkg/a.cc", 3), "https://host/blob/main/"),
            "`pkg/a.cc:3 <https://host/blob/main/pkg/a.cc?plain=1#L3>`__",
        )

    def test_files_outside_the_repository_are_literals(self):
        for path in ("external/other+/a.trlc", "bazel-out/bin/a.trlc"):
            link = ItemNaming.location_link(File_Reference(path, 3), "https://host/blob/main/")
            self.assertEqual(link, f"``{path}:3``")

    def test_file_reference_without_file_is_unknown(self):
        link = ItemNaming.location_link(File_Reference("", 3), "https://host/blob/main/")
        self.assertEqual(link, "unknown location")


class StampedSourceRootTest(unittest.TestCase):
    def _source_root(self, status):
        with tempfile.TemporaryDirectory() as directory:
            path = os.path.join(directory, "stable-status.txt")
            with open(path, "w", encoding="UTF-8") as fd:
                fd.write(status)
            return stamped_source_root("https://host/repo/", path)

    def test_commit_and_workspace_prefix_build_the_url(self):
        status = "BUILD_USER me\nSTABLE_GIT_COMMIT abc\nSTABLE_GIT_PREFIX examples/a/\n"
        self.assertEqual(self._source_root(status), "https://host/repo/blob/abc/examples/a/")

    def test_empty_prefix_is_the_repository_root(self):
        self.assertEqual(
            self._source_root("STABLE_GIT_COMMIT abc\nSTABLE_GIT_PREFIX \n"), "https://host/repo/blob/abc/"
        )

    def test_status_without_commit_gives_no_links(self):
        self.assertEqual(self._source_root("BUILD_USER me\n"), "")


class ItemTitleTest(unittest.TestCase):
    def test_title_is_status_badge_name_and_kind_badge(self):
        item = _item("System Requirements", "pkg.A_b", Tracing_Status.MISSING)
        self.assertIn(
            ".. dropdown:: :bdg-danger-line:`MISSING` pkg.A\\_b :bdg-muted-line:`TRLC Requirement`", _card(item)
        )

    def test_every_status_has_a_badge_and_only_quiet_ones_are_outlined_green(self):
        for status in Tracing_Status:
            self.assertIn(status.name, TracingClassifier.STATUS_BADGES)
        self.assertEqual(TracingClassifier.status_badge("OK"), ":bdg-success-line:`OK`")
        self.assertEqual(TracingClassifier.status_badge("PARTIAL"), ":bdg-warning:`PARTIAL`")
        self.assertNotEqual(TracingClassifier.status_badge("MISSING"), TracingClassifier.status_badge("ERROR"))

    def test_test_case_coverage_kind_is_not_the_framework_name(self):
        item = _activity("test_case_coverage", "")
        self.assertEqual(ItemNaming.item_kind_str(item), "Test case")

    def test_only_items_with_issues_start_open(self):
        self.assertNotIn(":open:", _card(_item("System Requirements", "A")))
        self.assertNotIn(":open:", _card(_item("System Requirements", "A", Tracing_Status.JUSTIFIED)))
        self.assertIn(":open:", _card(_item("System Requirements", "A", Tracing_Status.PARTIAL)))


class ItemBodyTest(unittest.TestCase):
    def test_traces_are_bullets_led_by_their_level_in_policy_order_and_sorted(self):
        target_b = _item("Unit Test", "B")
        target_a = _item("Unit Test", "A")
        same_name = _item("System Requirements", "A")
        same_name.tag = Tracing_Tag("req", "A_sys")
        item = _item("System Requirements", "X")
        item.ref_down = [target_b.tag, target_a.tag, same_name.tag]
        report = _report(item, target_b, target_a, same_name, levels=("System Requirements", "Unit Test"))
        card = _card(item, report)
        lines = [line.strip() for line in card.splitlines() if line.strip().startswith("* ")]
        self.assertEqual(len(lines), 3)
        self.assertTrue(lines[0].startswith("* :bdg-muted-line:`System Requirements` :ref:`A <"), lines[0])
        self.assertTrue(lines[1].startswith("* :bdg-muted-line:`Unit Test` :ref:`A <"), lines[1])
        self.assertTrue(lines[2].startswith("* :bdg-muted-line:`Unit Test` :ref:`B <"), lines[2])

    def test_traces_and_source_are_fields_without_separators(self):
        target = _item("Unit Test", "T")
        item = _item("System Requirements", "X")
        item.ref_down = [target.tag]
        item.ref_up = [target.tag]
        card = _card(item, _report(item, target))
        for field in (":Traces to:", ":Derived from:", ":Source: ``a.trlc:1``"):
            self.assertIn(f"   {field}", card)
        self.assertNotIn("<hr>", card)
        self.assertNotIn("**Traces to:**", card)

    def test_requirement_status_is_a_field(self):
        item = _item("System Requirements", "X")
        item.status = "valid"
        self.assertIn("   :Status: \\ valid", _card(item))

    def test_unknown_location_gives_no_source_field(self):
        item = _item("System Requirements", "X")
        item.location = Void_Reference()
        self.assertNotIn(":Source:", _card(item))

    def test_justification_is_a_field(self):
        item = _item("System Requirements", "X", Tracing_Status.JUSTIFIED)
        item.just_down = ["a_b", "c"]
        self.assertIn("   :Justifications: \\ a\\_b; c", _card(item))

    def test_issue_card_takes_the_status_of_the_item(self):
        for status in ("PARTIAL", "MISSING", "ERROR"):
            item = _item("System Requirements", "X", Tracing_Status[status], ["missing reference to Unit Test"])
            card = _card(item)
            self.assertIn(f":class-card: lobster-issue-card lobster-issue-{status.lower()}", card)
            self.assertIn("* missing reference to Unit Test", card)

    def test_issues_sit_in_the_field_of_their_direction(self):
        item = _item(
            "System Requirements",
            "X",
            Tracing_Status.ERROR,
            ["missing reference to Unit Test", "missing up reference", "something else"],
        )
        lines = _card(item).splitlines()
        positions = {name: lines.index(f"   :{name}:") for name in ("Traces to", "Derived from", "Issues")}
        card_at = [i for i, line in enumerate(lines) if line.strip() == ".. card::"]
        self.assertEqual(len(card_at), 3)
        self.assertEqual([positions["Traces to"] < c for c in card_at], [True, True, True])
        self.assertLess(positions["Traces to"], positions["Derived from"])
        self.assertLess(positions["Derived from"], positions["Issues"])

    def test_item_without_traces_has_no_empty_fields(self):
        card = _card(_item("System Requirements", "X"))
        self.assertNotIn(":Traces to:", card)
        self.assertNotIn(":Derived from:", card)
        self.assertNotIn(":Issues:", card)


class LevelPageTest(unittest.TestCase):
    def test_summary_badges_show_coverage_ok_and_issues(self):
        items = [_item("L", "A"), _item("L", "B", Tracing_Status.MISSING), _item("L", "C", Tracing_Status.ERROR)]
        data = SimpleNamespace(coverage=100 / 3, ok=1, items=3)
        text = "\n".join(LevelSummaryBuilder.build(data, items))
        self.assertIn(".. rst-class:: lobster-level-summary", text)
        self.assertIn(":bdg-warning:`33.3% covered`", text)
        self.assertIn(":bdg-muted-line:`1 of 3 OK`", text)
        self.assertIn(":bdg-danger:`2 issues`", text)

    def test_summary_without_issues_has_no_issue_badge(self):
        data = SimpleNamespace(coverage=100.0, ok=1, items=1)
        text = "\n".join(LevelSummaryBuilder.build(data, [_item("L", "A")]))
        self.assertIn(":bdg-success-line:`100.0% covered`", text)
        self.assertNotIn("issue", text)

    def test_one_issue_is_singular(self):
        data = SimpleNamespace(coverage=0.0, ok=0, items=1)
        text = "\n".join(LevelSummaryBuilder.build(data, [_item("L", "A", Tracing_Status.MISSING)]))
        self.assertIn(":bdg-danger:`0.0% covered`", text)
        self.assertIn(":bdg-danger:`1 issue`", text)

    def test_issues_and_ok_items_get_counted_sub_headings(self):
        items = [_item("L", "B"), _item("L", "A", Tracing_Status.PARTIAL), _item("L", "C")]
        lines = LevelSectionBuilder(items, _report(*items), "", "~").build()
        self.assertIn("Issues (1)", lines)
        self.assertIn("OK (2)", lines)
        self.assertLess(lines.index("Issues (1)"), lines.index("OK (2)"))
        self.assertEqual(lines[lines.index("Issues (1)") + 1], "~" * len("Issues (1)"))
        self.assertEqual(lines[lines.index("Issues (1)") - 2], ".. rst-class:: lobster-group")

    def test_level_without_issues_has_no_sub_headings(self):
        items = [_item("L", "A"), _item("L", "B")]
        text = "\n".join(LevelSectionBuilder(items, _report(*items), "", "-").build())
        self.assertNotIn("OK (", text)
        self.assertNotIn("Issues (", text)

    def test_items_without_a_location_are_sorted_by_name(self):
        items = [_item("L", n) for n in ("C", "A", "B")]
        for it in items:
            it.location = Void_Reference()
        text = "\n".join(LevelSectionBuilder(items, _report(*items), "", "-").build())
        self.assertLess(text.index(" A "), text.index(" B "))
        self.assertLess(text.index(" B "), text.index(" C "))

    def test_pages_put_the_summary_before_the_items(self):
        item = _item("System Requirements", "A", Tracing_Status.MISSING)
        page = write_rst_pages(_report(item))["system_requirements.rst"]
        self.assertLess(page.index("lobster-level-summary"), page.index(".. dropdown::"))
        self.assertNotIn("**Coverage:**", page)


def make_activity(name, *, level="Unit Test", status=Tracing_Status.OK, framework="GoogleTest") -> Activity:
    """Build an activity whose tag is unique within its level."""
    item = Activity(
        tag=Tracing_Tag(level.replace(" ", "-"), name),
        location=Void_Reference(),
        framework=framework,
        kind="test",
        text=":Given: a pool\n:Then: allocation succeeds",
    )
    item.set_level(level)
    item.tracing_status = status
    return item


class ParameterizedTests(unittest.TestCase):
    """Check folding at render time without changing instance-level evidence."""

    def test_identical_instances_share_dropdown_and_keep_every_item_anchor(self):
        """All instance anchors precede the shared dropdown."""
        req = _item("System Requirements", "Allocation")
        tests = [make_activity(f"Small/Pool:Spec/{i}") for i in range(3)]
        for test in tests:
            test.ref_up = [req.tag]

        page = write_rst_pages(_report(req, *tests))["unit_test.rst"]

        self.assertEqual(page.count(".. dropdown::"), 1)
        dropdown = page.index(".. dropdown:: :bdg-success-line:`OK` Small/Pool:Spec/\\*")
        for test in tests:
            anchor = f'<span id="{ItemNaming.item_label(test)}"></span>'
            self.assertLess(page.index(anchor), dropdown)
            self.assertEqual(page.count(anchor), 1)
        self.assertIn("   **Instances:** 3\n\n   .. pull-quote::", page)
        self.assertIn(":bdg-muted-line:`3 of 3 OK`", page)

    def test_different_card_evidence_keeps_instances_separate(self):
        """Each displayed field can prevent folding."""
        req = _item("System Requirements", "Allocation")
        for field, value in (
            ("tracing_status", Tracing_Status.OK),
            ("ref_up", [req.tag]),
            ("ref_down", [req.tag]),
            ("text", ":Given: no capacity\n:Then: allocation fails"),
            ("messages", ["missing up reference"]),
            ("location", File_Reference("pool.cc", 1)),
            ("kind", "integration test"),
            ("just_up", ["external verification"]),
        ):
            with self.subTest(field=field):
                first = make_activity("Small/Pool:Spec/0", status=Tracing_Status.JUSTIFIED)
                second = make_activity("Small/Pool:Spec/1", status=Tracing_Status.JUSTIFIED)
                setattr(second, field, value)

                page = write_rst_pages(_report(req, first, second))["unit_test.rst"]

                self.assertEqual(page.count(".. dropdown::"), 2)
                self.assertNotIn("**Instances:**", page)

    def test_missing_instances_share_one_open_dropdown_and_issue_row(self):
        """Presentation folds issues but summary counts stay per instance."""
        tests = [make_activity(f"Small/Pool:Spec/{i}", status=Tracing_Status.MISSING) for i in range(3)]
        for test in tests:
            test.messages = ["missing up reference"]

        pages = write_rst_pages(_report(*tests))

        page = pages["unit_test.rst"]
        self.assertEqual(page.count(".. dropdown::"), 1)
        self.assertEqual(page.count("   :open:"), 1)
        self.assertIn("Issues (3)", page)
        self.assertIn(":bdg-muted-line:`0 of 3 OK` :bdg-danger:`3 issues`", page)
        issues = pages["issues.rst"]
        self.assertEqual(issues.count("   * - :bdg-danger-line:`MISSING`"), 1)
        self.assertIn(
            f":ref:`Small/Pool:Spec/\\* <{ItemNaming.item_label(tests[0])}>` (3 instances)",
            issues,
        )
        self.assertIn("     - no upward trace", issues)

    def test_family_with_mixed_status_folds_each_status_separately(self):
        """Issue and OK instances split into separate dropdowns, each with its own count and anchors."""
        ok = [make_activity(f"Small/Pool:Spec/{i}") for i in range(3)]
        missing = [make_activity(f"Small/Pool:Spec/{i}", status=Tracing_Status.MISSING) for i in (3, 4)]
        for test in missing:
            test.messages = ["missing up reference"]

        page = write_rst_pages(_report(*ok, *missing))["unit_test.rst"]

        self.assertEqual(page.count(".. dropdown::"), 2)
        self.assertIn("   **Instances:** 3\n", page)
        self.assertIn("   **Instances:** 2\n", page)
        for test in (*ok, *missing):
            label = ItemNaming.item_label(test)
            self.assertEqual(page.count(f'id="{label}"') + page.count(f".. _{label}:"), 1)

    def test_typed_instances_fold_but_other_frameworks_and_kinds_do_not(self):
        """Slashes alone do not make an item a GoogleTest instance."""
        tests = [make_activity(f"Pool/{i}:Spec") for i in range(2)]
        other_activities = [make_activity(f"Other/{i}:Spec", framework="Other") for i in range(2)]
        reqs = [_item("Unit Test", f"Req/{i}:Spec", framework="GoogleTest") for i in range(2)]

        page = write_rst_pages(_report(*tests, *other_activities, *reqs))["unit_test.rst"]

        self.assertIn("Pool/\\*:Spec", page)
        self.assertEqual(page.count(".. dropdown::"), 5)
        self.assertEqual(page.count("**Instances:**"), 1)

    def test_requirement_refs_fold_by_family_and_level_not_by_card_body(self):
        """A grouped link still identifies the level when two levels share a family name."""
        req = _item("System Requirements", "Allocation")
        tests = [
            make_activity("Small/Pool:Spec/0"),
            make_activity("Small/Pool:Spec/1", status=Tracing_Status.MISSING),
            make_activity("Small/Pool:Spec/2"),
        ]
        integration = make_activity("Small/Pool:Spec/0", level="Integration Test")
        plain = make_activity("Pool:Other")
        req.ref_down = [
            integration.tag,
            tests[2].tag,
            plain.tag,
            tests[0].tag,
            tests[1].tag,
            Tracing_Tag("req", "Lost"),
        ]
        levels = ("System Requirements", "Unit Test", "Integration Test")
        report = _report(req, *tests, integration, plain, levels=levels)

        page = write_rst_pages(report)["system_requirements.rst"]

        self.assertEqual(page.count("3 instances"), 1)
        self.assertIn(
            f":ref:`Small/Pool:Spec/\\* <{ItemNaming.item_label(tests[1])}>` (3 instances, 1 with issues)", page
        )
        self.assertIn(f":ref:`Pool:Other <{ItemNaming.item_label(plain)}>`", page)
        self.assertIn(f":ref:`Small/Pool:Spec/0 <{ItemNaming.item_label(integration)}>`", page)
        self.assertIn(":bdg-warning-line:`Unresolved` :literal:`req Lost`", page)
        for test in (tests[0], tests[2]):
            self.assertNotIn(ItemNaming.item_label(test), page)

    def test_unresolved_marker_is_rejected(self):
        """An indented marker would leave its instances without an anchor."""
        with self.assertRaisesRegex(ValueError, "Unresolved item anchor marker in page 'a.rst'"):
            resolve_item_anchors({"a.rst": "   .. lobster-anchors: lobster-item-1\n"})

    def test_only_linked_instances_get_a_label(self):
        """The other instances keep a plain HTML id, which is cheaper for large families."""
        req = _item("System Requirements", "Allocation")
        tests = [make_activity(f"Small/Pool:Spec/{i}") for i in range(3)]
        req.ref_down = [test.tag for test in tests]
        labels = [ItemNaming.item_label(test) for test in tests]

        pages = write_rst_pages(_report(req, *tests))

        page = pages["unit_test.rst"]
        self.assertIn(f".. _{labels[0]}:", page)
        self.assertEqual(page.count(".. _lobster-item-"), 1)
        for label in labels[1:]:
            self.assertIn(f'<span id="{label}"></span>', page)
            self.assertNotIn(f".. _{label}:", page)
        self.assertNotIn(".. lobster-anchors:", "".join(pages.values()))

    def test_sphinx_resolves_links_and_keeps_every_instance_anchor(self):
        """Exercise the labels and the plain ids in the real Sphinx builder."""
        req = _item("System Requirements", "Allocation")
        small = [make_activity(f"Small/Pool:Spec/{i}") for i in range(3)]
        large = [make_activity(f"Large/Pool:Spec/{i}") for i in range(130)]
        tests = [*small, *large]
        req.ref_down = [test.tag for test in tests]
        labels = [ItemNaming.item_label(test) for test in tests]
        pages = write_rst_pages(_report(req, *tests))

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "conf.py").write_text('extensions = ["sphinx_design"]\n', encoding="utf-8")
            for name, text in pages.items():
                (root / name).write_text(text, encoding="utf-8")
            output = root / "html"
            warnings = io.StringIO()
            with docutils_namespace():
                app = Sphinx(root, root, output, root / "doctrees", "html", status=None, warning=warnings)
                app.build()

            label_warnings = [line for line in warnings.getvalue().splitlines() if "lobster-item-" in line]
            self.assertEqual(label_warnings, [])
            source = (output / "system_requirements.html").read_text(encoding="utf-8")
            target = (output / "unit_test.html").read_text(encoding="utf-8")
            self.assertIn(f'href="unit_test.html#{labels[0]}"', source)
            self.assertIn(f'href="unit_test.html#{labels[3]}"', source)
            for label in labels:
                self.assertIn(f'id="{label}"', target)


class OverviewTest(unittest.TestCase):
    def _report(self):
        return _report(
            _item("System Requirements", "A"),
            _item("System Requirements", "B", Tracing_Status.PARTIAL, ["missing reference to Unit Test"]),
            _item("Unit Test", "C", Tracing_Status.ERROR, ["x_y", "missing up reference"]),
            _item("Unit Test", "D", Tracing_Status.MISSING),
        )

    def test_cards_show_coverage_issues_items_and_levels(self):
        text = "\n".join(SummaryGridBuilder(self._report()).build(("doc", "issues")))
        self.assertIn(".. grid-item-card:: Coverage", text)
        self.assertIn("25.0%", text)
        self.assertIn("1 of 4 items OK", text)
        self.assertIn("      3\n", text)
        self.assertIn("1 error · 1 missing · 1 partial", text)
        self.assertIn("lobster-stat-missing", text)
        self.assertIn("      0 / 2\n", text)

    def test_cards_of_a_clean_report_are_quiet(self):
        report = _report(_item("System Requirements", "A"), levels=("System Requirements",))
        text = "\n".join(SummaryGridBuilder(report).build(("doc", "issues")))
        self.assertIn("No issues", text)
        self.assertIn("100.0%", text)
        self.assertIn("1 / 1", text)
        self.assertNotIn("lobster-stat-missing", text)
        self.assertNotIn("lobster-stat-partial", text)

    def test_issues_table_has_one_row_per_item_in_policy_order(self):
        text = "\n".join(IssuesListBuilder(self._report()).build(_level_ref))
        self.assertIn(":class: lobster-issues", text)
        self.assertEqual(text.count("   * - :bdg-"), 3)
        self.assertLess(text.index(":bdg-warning:`PARTIAL`"), text.index(":bdg-danger:`ERROR`"))
        self.assertIn("     - :doc:`Unit Test`", text)

    def test_issues_table_lists_several_problems_as_bullets_and_none_as_a_hint(self):
        lines = IssuesListBuilder(self._report()).build(_level_ref)
        error_row = lines.index("   * - :bdg-danger:`ERROR`")
        self.assertEqual(lines[error_row + 3], "     - * x\\_y")
        self.assertEqual(lines[error_row + 4], "       * no upward trace")
        self.assertIn("     - see item", lines)

    def test_no_issues_says_so(self):
        report = _report(_item("System Requirements", "A"))
        self.assertEqual(IssuesListBuilder(report).build(_level_ref), ["No traceability issues found."])

    def test_coverage_table_marks_only_levels_with_gaps(self):
        text = "\n".join(CoverageGridBuilder(self._report()).build(_level_ref))
        self.assertIn(":class: lobster-coverage", text)
        self.assertIn("     - :bdg-warning:`50.0%`", text)
        self.assertIn("     - :bdg-danger:`0.0%`", text)
        self.assertIn("     - 1 / 2", text)
        clean = "\n".join(CoverageGridBuilder(_report(_item("System Requirements", "A"))).build(_level_ref))
        self.assertIn("     - 100.0%", clean)
        self.assertNotIn("bdg-success", clean)

    def test_overview_is_summary_and_coverage_only(self):
        index = write_rst_pages(self._report())["index.rst"]
        self.assertLess(index.index(".. grid::"), index.index(".. rubric:: Coverage Summary"))
        for moved in ("Tracing Policy", "lobster-issues", "<svg"):
            self.assertNotIn(moved, index)
        self.assertTrue(index.startswith("#" * len("Traceability Report")))
        self.assertIn("LOBSTER version", index)

    def test_policy_has_its_own_page_between_overview_and_issues(self):
        pages = write_rst_pages(self._report())
        self.assertTrue(pages["tracing_policy.rst"].startswith("Tracing Policy\n=============="))
        self.assertIn("<svg", pages["tracing_policy.rst"])
        index = pages["index.rst"]
        self.assertLess(index.index("Overview <self>"), index.index("   tracing_policy\n"))
        self.assertLess(index.index("   tracing_policy\n"), index.index("   issues\n"))

    def test_issues_card_links_to_the_issues_page_or_section(self):
        multi = write_rst_pages(self._report())["index.rst"]
        self.assertIn("      :link: issues\n      :link-type: doc", multi)
        self.assertEqual(multi.count(":link:"), 1)
        single = write_rst(self._report())
        self.assertIn("      :link: lobster-issues\n      :link-type: ref", single)

    def test_issues_have_their_own_page(self):
        pages = write_rst_pages(self._report())
        self.assertTrue(pages["issues.rst"].startswith("Issues\n======"))
        self.assertIn(":class: lobster-issues", pages["issues.rst"])
        self.assertIn("   issues\n", pages["index.rst"])

    def test_a_level_named_issues_does_not_take_the_issues_page(self):
        report = _report(_item("Issues", "A", Tracing_Status.MISSING), levels=("Issues",))
        pages = write_rst_pages(report)
        self.assertEqual(sorted(pages), ["index.rst", "issues.rst", "issues_1.rst", "tracing_policy.rst"])
        self.assertIn(":class: lobster-issues", pages["issues.rst"])

    def test_level_pages_never_share_a_name(self):
        levels = ("Index", "Issues", "Issues 1")
        pages = write_rst_pages(_report(_item("Index", "A"), levels=levels))
        self.assertEqual(
            sorted(pages),
            ["index.rst", "index_1.rst", "issues.rst", "issues_1.rst", "issues_1_1.rst", "tracing_policy.rst"],
        )

    def test_overview_has_its_own_uncaptioned_toctree(self):
        index = write_rst_pages(self._report())["index.rst"]
        first = index.index(".. toctree::")
        self.assertIn("Overview <self>", index[first : first + 60])
        self.assertNotIn(":caption:", index[first : index.index("Overview <self>")])
        self.assertEqual(index.count("Overview <self>"), 1)

    def test_single_page_has_policy_and_issues_after_the_overview_and_sub_headings_below_the_levels(self):
        rst = write_rst(self._report())
        self.assertLess(rst.index(".. rubric:: Coverage Summary"), rst.index("Tracing Policy\n=============="))
        self.assertLess(rst.index("<svg"), rst.index(".. _lobster-issues:"))
        self.assertLess(rst.index(".. _lobster-issues:"), rst.index("Requirements and Specification"))
        self.assertIn("Issues (1)\n~~~~~~~~~~", rst)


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
