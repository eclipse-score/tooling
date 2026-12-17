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
RST block builder classes for the RST report tool.

Each class accepts LOBSTER report data and returns RST lines via a ``build()``
method.  Lines can be joined with ``"\\n".join(lines)`` to form valid RST.

Classes
-------
* :class:`ItemCardBuilder`      -- one item as a sphinx-design dropdown
* :class:`LevelSummaryBuilder`  -- the badge row at the top of a level
* :class:`LevelSectionBuilder`  -- all items for one level (Issues + OK)
* :class:`SummaryGridBuilder`   -- overview cards: coverage, issues, items, levels
* :class:`CoverageGridBuilder`  -- coverage table
* :class:`IssuesListBuilder`    -- table of the items with issues

Module-level helpers
--------------------
* :data:`_KIND_ORDER`     -- canonical display order for level kinds
* :func:`_build_page_map` -- ``{level_name: page_stem}`` mapping
* :func:`_fold_gtests`    -- groups identical GoogleTest instances of one level
* :func:`_card_fingerprint` -- display fields that must agree for instances to share a dropdown
* :func:`resolve_item_anchors` -- expands the instance anchors of rendered pages
"""

import re
from collections import Counter
from collections.abc import Callable, Iterable

from lobster.common.items import Activity, Item, Requirement, Tracing_Status
from lobster.common.location import Void_Reference
from lobster.common.report import Report

from ._helpers import ItemNaming, RstUtils, TracingClassifier
from .gtest_instances import Fold, fold

#: Page stems and cross-reference labels of the issues and the tracing policy in multi-page and single-page output.
ISSUES_PAGE = "issues"
ISSUES_LABEL = "lobster-issues"
POLICY_PAGE = "tracing_policy"

#: Comment line before a dropdown that lists the labels of its members, until :func:`resolve_item_anchors`.
_ANCHOR_MARKER = ".. lobster-anchors: "
_ANCHOR_MARKER_LINE = re.compile(r"^\.\. lobster-anchors: (.*)$", re.MULTILINE)
_LINKED_LABEL = re.compile(r"<(lobster-item-[0-9a-f]+)>")

#: Canonical display order: list of ``(kind_value, section_title)`` pairs.
_KIND_ORDER = [
    ("requirements", "Requirements and Specification"),
    ("implementation", "Implementation"),
    ("activity", "Verification and Validation"),
]


def _build_page_map(report: Report) -> dict[str, str]:
    """Build a mapping from level name to filesystem-safe page stem.

    A stem already taken, by another level or by one of the report's own pages,
    gets a numeric suffix.

    Args:
        report: The loaded LOBSTER report.

    Returns:
        A ``dict`` of ``{level_name: page_stem}`` where every value is a
        unique, filesystem-safe string without a file extension.
    """
    taken = {"index", ISSUES_PAGE, POLICY_PAGE}
    page_map: dict[str, str] = {}
    for level_name in report.config:
        base = stem = ItemNaming.level_page_name(level_name)
        suffix = 0
        while stem in taken:
            suffix += 1
            stem = f"{base}_{suffix}"
        taken.add(stem)
        page_map[level_name] = stem
    return page_map


def _item_level(item: Item) -> str:
    level = item.level
    if level is None:
        raise ValueError(f"Report item {item.tag.key()} has no tracing level")
    return level


def _fold_gtests(items: Iterable[Item], fingerprint: Callable[[Item], object]) -> list[Fold[Item]]:
    tests: dict[str, list[Item]] = {}
    groups: list[Fold[Item]] = []
    for item in items:
        if isinstance(item, Activity) and item.framework == "GoogleTest":
            tests.setdefault(_item_level(item), []).append(item)
        else:
            groups.append(Fold(item.name, item, (item,)))
    for level_tests in tests.values():
        groups.extend(fold(level_tests, uid=lambda item: item.name, fingerprint=fingerprint))
    return groups


def _card_fingerprint(item: Item) -> tuple:
    """Return the display fields that must agree before sharing a dropdown."""
    return (
        item.tracing_status,
        sorted(ref.key() for ref in item.ref_down),
        sorted(ref.key() for ref in item.ref_up),
        TracingClassifier.categorize(item.messages),
        item.text,
        item.just_global + item.just_up + item.just_down,
        item.location.to_json(),
        ItemNaming.item_kind_str(item),
    )


def _status_name(item: Item) -> str:
    return item.tracing_status.name if item.tracing_status else "UNKNOWN"


def _item_ref(group: Fold[Item]) -> str:
    """Return a link to the group; it targets the first member with issues, else the representative."""
    count = len(group.members)
    flagged = [member for member in group.members if not TracingClassifier.is_ok(member)]
    target = flagged[0] if flagged else group.representative
    if count == 1:
        suffix = ""
    elif flagged and len(flagged) < count:
        suffix = f" ({count} instances, {len(flagged)} with issues)"
    else:
        suffix = f" ({count} instances)"
    return f":ref:`{RstUtils.escape(group.name)} <{ItemNaming.item_label(target)}>`{suffix}"


def _item_targets(group: Fold[Item]) -> list[str]:
    """Return the marker for the anchors of every member; :func:`resolve_item_anchors` expands it."""
    return [_ANCHOR_MARKER + " ".join(ItemNaming.item_label(member) for member in group.members), ""]


def resolve_item_anchors(pages: dict[str, str]) -> dict[str, str]:
    """Expand the anchor markers of rendered *pages*.

    A member that some ``:ref:`` of the pages links to gets a Sphinx label. Every other member gets a plain HTML
    id, which is much cheaper for large instance families.

    Raises:
        ValueError: A marker is left, for example because it is indented, so its members would get no anchor.
    """
    referenced = {label for text in pages.values() for label in _LINKED_LABEL.findall(text)}

    def expand(match: re.Match) -> str:
        labels = match.group(1).split()
        plain = [label for label in labels if label not in referenced]
        out = []
        if plain:
            out += [".. raw:: html", "", "   " + "".join(f'<span id="{label}"></span>' for label in plain), ""]
        out += [f".. _{label}:" for label in labels if label in referenced]
        return "\n".join(out)

    resolved = {name: _ANCHOR_MARKER_LINE.sub(expand, text) for name, text in pages.items()}
    for name, text in resolved.items():
        if _ANCHOR_MARKER in text:
            raise ValueError(f"Unresolved item anchor marker in page {name!r}")
    return resolved


class ItemCardBuilder:
    """Build a sphinx-design dropdown for a LOBSTER item or a group of instances.

    * **Title** -- status badge, item name and kind badge; ``:class-title:`` carries
      the status colour and ``:class-container:`` the ``lobster-*`` hooks a site
      styles.
    * **Body** -- description, then one field list: workflow status, the traces
      grouped by level, justifications, issues and the source location.

    Usage::

        lines = ItemCardBuilder(item, report, source_root).build()

    The lines start with an anchor marker; pass the pages through :func:`resolve_item_anchors` before they are written.
    """

    def __init__(self, item: Item | Fold[Item], report: Report, source_root: str = ""):
        """Initialise the builder.

        Args:
            item: The LOBSTER item or group of instances to render.
            report: The full report, needed to resolve cross-references.
            source_root: Optional URL prefix prepended to plain file-reference
                paths (see :meth:`ItemNaming.location_link`).
        """
        self._group: Fold[Item] = Fold(item.name, item, (item,)) if isinstance(item, Item) else item
        self._report = report
        self._source_root = source_root

    def build(self) -> list:
        """Return RST lines for the item dropdown.

        OK and JUSTIFIED items start closed (low visual weight); all other
        statuses start open.

        Returns:
            A list of RST lines ending with a blank string.
        """
        group = self._group
        item = group.representative
        e = RstUtils.escape
        status = _status_name(item)
        down_msgs, up_msgs, gen_msgs = TracingClassifier.categorize(item.messages)
        badge = TracingClassifier.status_badge(status)
        title = f"{badge} {e(group.name)} :bdg-muted-line:`{e(ItemNaming.item_kind_str(item))}`"

        # lobster-trace: rst_req.RST_Report_Item_Details
        # lobster-trace: UseCases.Colored_Findings
        out = [*_item_targets(group), f".. dropdown:: {title}"]
        if not TracingClassifier.is_ok(item):
            out.append("   :open:")
        out.append(f"   :class-container: {TracingClassifier.card_container_class(status)}")
        out.append(f"   :class-title: {TracingClassifier.card_header_class(status)}")
        out.append("")

        body = [f"**Instances:** {len(group.members)}", ""] if len(group.members) > 1 else []

        # Description / specification text
        if isinstance(item, (Requirement, Activity)) and item.text:
            body += [".. pull-quote::", ""]
            body += [f"   {line}".rstrip() for line in RstUtils.description(item)]
            body.append("")

        # Workflow status (requirements only)
        if isinstance(item, Requirement) and item.status:
            body += RstUtils.field("Status", [item.status]) + [""]

        # lobster-trace: UseCases.List_Requirements_to_Tests
        # lobster-trace: UseCases.List_Tests_to_Requirements
        body += self._field("Traces to", item.ref_down, down_msgs, status)

        # lobster-trace: UseCases.List_Requirements_without_Tests
        # lobster-trace: UseCases.List_Tests_without_Requirements
        body += self._field("Derived from", item.ref_up, up_msgs, status)

        if item.tracing_status == Tracing_Status.JUSTIFIED:
            justifications = item.just_global + item.just_up + item.just_down
            if justifications:
                body += RstUtils.field("Justifications", ["; ".join(justifications)]) + [""]

        # General messages (not clearly upward or downward)
        body += self._field("Issues", [], gen_msgs, status)

        # lobster-trace: UseCases.Item_GitHub_Source
        # lobster-trace: UseCases.Show_codebeamer_links
        if not isinstance(item.location, Void_Reference):
            body += [f":Source: {ItemNaming.location_link(item.location, self._source_root)}", ""]

        out += [f"   {line}".rstrip() for line in body]
        if not body:
            out.append("")
        return out

    def _field(self, name: str, refs, msgs: list, status: str) -> list:
        """Return the field *name*: the traces *refs* grouped by level, then the issue card for *msgs*.

        Returns an empty list when there is nothing to show.
        """
        lines = self._grouped_refs(refs)
        if msgs:
            if lines:
                lines.append("")
            lines += self._issue_card(msgs, status)
        if not lines:
            return []
        return [f":{name}:"] + [f"   {line}".rstrip() for line in lines] + [""]

    @staticmethod
    def _issue_card(msgs: list, status: str) -> list:
        """Return the card listing issue messages, coloured by the item's status."""
        e = RstUtils.escape
        return [".. card::", f"   :class-card: {TracingClassifier.issue_card_class(status)}", ""] + [
            f"   * {e(msg)}" for msg in msgs
        ]

    def _grouped_refs(self, refs) -> list:
        """Resolve tracing references to one bullet per target or group, led by its level badge.

        Known items are ``:ref:`` links; the levels follow the policy and the
        names are sorted within a level. Unresolvable references fall back to a
        code literal of the reference key, last, under an ``Unresolved`` badge.

        Args:
            refs: An iterable of reference objects with a ``key()`` method.

        Returns:
            A list of RST bullet lines.
        """
        e = RstUtils.escape
        order = {name: index for index, name in enumerate(self._report.config)}
        targets: dict[str, Item] = {}
        unresolved = set()
        for ref in refs:
            key = ref.key()
            ref_item = self._report.items.get(key)
            if ref_item is None:
                unresolved.add(key)
            else:
                targets[key] = ref_item

        def by_level_and_name(group: Fold[Item]) -> tuple[int, str, str]:
            level = _item_level(group.representative)
            return (order.get(level, len(order)), level, group.name)

        groups = _fold_gtests(sorted(targets.values(), key=lambda item: item.name), fingerprint=lambda _: None)
        lines = [
            f"* :bdg-muted-line:`{e(_item_level(group.representative))}` {_item_ref(group)}"
            for group in sorted(groups, key=by_level_and_name)
        ]
        lines += [f"* :bdg-warning-line:`Unresolved` :literal:`{e(key)}`" for key in sorted(unresolved)]
        return lines


class LevelSummaryBuilder:
    """Build the badge row at the top of a level: coverage, items OK and issues."""

    @staticmethod
    def build(data, items: list) -> list:
        """Return RST lines for the badge row.

        Args:
            data: The level's coverage figures (``coverage``, ``ok``, ``items``).
            items: The LOBSTER items of the level.

        Returns:
            A list of RST lines ending with a blank string.
        """
        issues = sum(1 for it in items if not TracingClassifier.is_ok(it))
        badges = [
            TracingClassifier.coverage_badge(f"{data.coverage:.1f}% covered", data.ok, data.items),
            f":bdg-muted-line:`{data.ok} of {data.items} OK`",
        ]
        if issues:
            badges.append(f":bdg-danger:`{issues} {'issue' if issues == 1 else 'issues'}`")
        return [".. rst-class:: lobster-level-summary", "", " ".join(badges), ""]


class LevelSectionBuilder:
    """Build the RST body for a single tracing level.

    Issue items (open dropdowns) are emitted before OK items (closed dropdowns).
    When a level has both, each group gets a sub-heading with its item count.

    Usage::

        lines = LevelSectionBuilder(items, report, source_root, "-").build()
    """

    def __init__(self, items: list, report: Report, source_root: str = "", heading_char: str = "-"):
        """Initialise the builder.

        Args:
            items: The list of LOBSTER items belonging to this level.
            report: The full report, needed for cross-reference resolution.
            source_root: Optional URL prefix prepended to file-reference paths.
            heading_char: Underline character of the ``Issues`` and ``OK`` sub-headings.
        """
        self._items = items
        self._report = report
        self._source_root = source_root
        self._heading_char = heading_char

    def build(self) -> list:
        """Return RST lines for the level body.

        Items are sorted by location, then name. Sub-headings appear only
        when the level has issues.

        Returns:
            A list of RST lines.
        """

        def order(group: Fold[Item]) -> tuple:
            return (group.representative.location.sorting_key(), group.name)

        issue_items = [it for it in self._items if not TracingClassifier.is_ok(it)]
        ok_items = [it for it in self._items if TracingClassifier.is_ok(it)]

        out = []
        for group, title in ((issue_items, "Issues"), (ok_items, "OK")):
            if group and issue_items:
                out += [".. rst-class:: lobster-group", ""]
                out += RstUtils.heading(f"{title} ({len(group)})", self._heading_char) + [""]
            for card in sorted(_fold_gtests(group, _card_fingerprint), key=order):
                out += ItemCardBuilder(card, self._report, self._source_root).build()

        if not out:
            out += ["No items recorded at this level.", ""]

        return out


class SummaryGridBuilder:
    """Build the overview cards: overall coverage, issues, items and complete levels.

    Usage::

        lines = SummaryGridBuilder(report).build()
    """

    #: Statuses in the order the issues card lists them.
    _WORST_FIRST = ("ERROR", "MISSING", "PARTIAL")

    def __init__(self, report: Report):
        """Initialise the builder.

        Args:
            report: The loaded LOBSTER report.
        """
        self._report = report

    def build(self, issues_link: tuple[str, str]) -> list:
        """Return RST lines for the card grid, ending with a blank string.

        Args:
            issues_link: ``(link_type, target)`` of the issues, as the ``:link-type:``
                (``doc`` or ``ref``) and ``:link:`` options of the Issues card.
        """
        figures = list(self._report.coverage.values())
        total = sum(c.items for c in figures)
        ok = sum(c.ok for c in figures)
        complete = sum(1 for c in figures if c.ok >= c.items)
        counts = Counter(
            it.tracing_status.name for it in self._report.items.values() if not TracingClassifier.is_ok(it)
        )
        issues = sum(counts.values())

        color = TracingClassifier.coverage_color(ok, total)
        coverage_state = {None: "ok", "warning": "partial", "danger": "missing"}[color]
        if counts["ERROR"] or counts["MISSING"]:
            issue_state = "missing"
        else:
            issue_state = "partial" if issues else "ok"
        issue_detail = " · ".join(f"{counts[s]} {s.lower()}" for s in self._WORST_FIRST if counts[s]) or "No issues"

        link_type, target = issues_link
        cards = [
            (
                "Coverage",
                f"{100.0 * ok / total:.1f}%" if total else "—",
                f"{ok} of {total} items OK",
                coverage_state,
                [],
            ),
            (
                "Issues",
                str(issues),
                issue_detail,
                issue_state,
                [f"      :link: {target}", f"      :link-type: {link_type}"],
            ),
            ("Items", str(total), f"in {len(figures)} levels", "neutral", []),
            (
                "Levels",
                f"{complete} / {len(figures)}",
                "fully covered",
                "ok" if complete == len(figures) else "partial",
                [],
            ),
        ]

        out = [".. grid:: 2 2 4 4", "   :gutter: 2", "   :class-container: lobster-summary", ""]
        for title, value, detail, state, options in cards:
            out += [
                f"   .. grid-item-card:: {title}",
                f"      :class-card: lobster-stat lobster-stat-{state}",
                *options,
                "",
                "      .. rst-class:: lobster-stat-value",
                "",
                f"      {value}",
                "",
                "      .. rst-class:: lobster-stat-detail",
                "",
                f"      {detail}",
                "",
            ]
        return out


class CoverageGridBuilder:
    """Build the coverage summary table.

    Emits a ``.. list-table::`` with per-level coverage statistics and links to
    each level. Levels that are not fully covered carry a coloured badge.

    Usage::

        ref_fn = lambda n: f":doc:`{n} <page_stem>`"
        lines = CoverageGridBuilder(report).build(ref_fn)
    """

    def __init__(self, report: Report):
        """Initialise the builder.

        Args:
            report: The loaded LOBSTER report, providing coverage data and config.
        """
        self._report = report

    def build(self, ref_fn: Callable[[str], str]) -> list:
        """Return RST lines for the coverage table.

        Args:
            ref_fn: A callable ``(level_name: str) -> str`` returning an RST
                cross-reference for the given level.  Use ``:ref:`` links for
                single-page output and ``:doc:`` links for multi-page output.

        Returns:
            A list of RST lines ending with a blank string.
        """
        # lobster-trace: UseCases.Item_Coverage
        # lobster-trace: rst_req.RST_Report_Coverage_Table
        lines = [
            ".. list-table::",
            "   :header-rows: 1",
            "   :widths: 40 20 20 20",
            "   :class: lobster-coverage",
            "",
            "   * - Level",
            "     - Kind",
            "     - Coverage",
            "     - Items OK",
        ]
        for level_name, level in self._report.config.items():
            data = self._report.coverage[level_name]
            lines.append(f"   * - {ref_fn(level_name)}")
            lines.append(f"     - {level.kind.capitalize()}")
            lines.append(
                f"     - {TracingClassifier.coverage_badge(f'{data.coverage:.1f}%', data.ok, data.items, quiet=True)}"
            )
            lines.append(f"     - {data.ok} / {data.items}")
        lines.append("")
        return lines


class IssuesListBuilder:
    """Build the table of the items with issues.

    One row per item or group: status badge, item, level and its problems, each with a
    cross-reference to the item's dropdown or level.

    Usage::

        lines = IssuesListBuilder(report).build(level_ref_fn)
    """

    def __init__(self, report: Report):
        """Initialise the builder.

        Args:
            report: The loaded LOBSTER report.
        """
        self._report = report

    def build(self, level_ref_fn: Callable[[str], str]) -> list:
        """Return RST lines for the issues table.

        Args:
            level_ref_fn: A callable ``(level_name: str) -> str`` returning an RST
                cross-reference for the given level.

        Returns:
            A list of RST lines.  If no issues exist, a single
            ``"No traceability issues found."`` line is returned.
        """
        # lobster-trace: rst_req.RST_Report_Issues_List
        # lobster-trace: UseCases.List_Findings
        order = {name: index for index, name in enumerate(self._report.config)}

        def by_level_location_and_name(group: Fold[Item]) -> tuple:
            item = group.representative
            return (order.get(_item_level(item), len(order)), item.location.sorting_key(), group.name)

        issues = (it for it in self._report.items.values() if not TracingClassifier.is_ok(it))
        groups = sorted(
            _fold_gtests(issues, lambda item: (_card_fingerprint(item), item.messages)), key=by_level_location_and_name
        )
        if not groups:
            return ["No traceability issues found."]

        lines = [
            ".. list-table::",
            "   :header-rows: 1",
            "   :widths: 12 33 25 30",
            "   :class: lobster-issues",
            "",
            "   * - Status",
            "     - Item",
            "     - Level",
            "     - Problem",
        ]
        for group in groups:
            item = group.representative
            tags = [TracingClassifier.issue_tag(message) for message in item.messages] or ["see item"]
            lines.append(f"   * - {TracingClassifier.status_badge(_status_name(item))}")
            lines.append(f"     - {_item_ref(group)}")
            lines.append(f"     - {level_ref_fn(_item_level(item))}")
            if len(tags) == 1:
                lines.append(f"     - {tags[0]}")
            else:
                lines.append(f"     - * {tags[0]}")
                lines += [f"       * {tag}" for tag in tags[1:]]
        return lines
