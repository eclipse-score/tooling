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
Primitive helpers for the RST report tool.

Organised into four static-method classes with focused concerns:

* :class:`RstUtils`            -- RST text escaping and heading generation
* :class:`ItemNaming`          -- label, page-name, and kind-string derivation
* :class:`TracingClassifier`   -- message classification and status-to-CSS mapping
* :class:`PolicyDiagramBuilder`-- inline SVG of the tracing policy
"""

from typing import Callable, Dict, Optional

import re
from urllib.parse import quote

from docutils.nodes import make_id
from lobster.common.report import Report
from lobster.common.location import (
    Void_Reference,
    File_Reference,
    Github_Reference,
    Codebeamer_Reference,
)
from lobster.common.items import Item, Requirement, Implementation, Activity, Tracing_Status
from lobster.common.policy_graph import PolicyEdge, PolicyNode, render_svg

# Framework and field names written by rules_score test_case_coverage (lobster_generator.py).
_TEST_CASE_COVERAGE = "test_case_coverage"
_TEST_CASE_FIELD = "Test case"
_RE_STEP_FIELD = re.compile(r"^Step (\d+) (precondition|action|expected)$")
_STEP_COLUMNS = ("precondition", "action", "expected")

# One ``:Name: value`` line, as written by lobster-gtest and test_case_coverage.
_RE_PLAIN_FIELD = re.compile(r"^:([^:\s][^:]*):(?:\s+(.*))?$")


class RstUtils:
    """Pure RST text-formatting utilities."""

    @staticmethod
    def escape(text: str) -> str:
        """Escape characters that carry special meaning in RST inline markup.

        The characters ``\\``, `` ` ``, ``*``, ``_``, and ``|`` are each
        prefixed with a backslash so they are treated as literals by Sphinx.

        Args:
            text: The plain-text string to escape.

        Returns:
            The escaped string, safe for use in any RST inline context.
        """
        for ch in ("\\", "`", "*", "_", "|"):
            text = text.replace(ch, "\\" + ch)
        return text

    @staticmethod
    def plain_block(text: str) -> list:
        """Return *text* as RST line-block lines, safe against block markup.

        The ``| `` prefix keeps lines starting with ``- ``, ``.. `` or ``:x:``
        from being parsed as lists, directives or fields.
        """
        return [("| " + RstUtils.escape(line)).rstrip() if line.strip() else "|" for line in text.splitlines()]

    @staticmethod
    def paragraph(text: str) -> str:
        """Escape *text* as one paragraph line that never starts or ends block markup.

        The leading escaped space keeps ``- x``, ``1. x`` or ``.. x`` from
        becoming lists or comments; ``:\\:`` keeps a trailing ``::`` literal.
        """
        text = RstUtils.escape(text)
        if text.endswith("::"):
            text = text[:-1] + "\\:"
        return "\\ " + text if text else ""

    @staticmethod
    def _split_fields(text: str) -> tuple[list[str], list[tuple[str, list[str]]]]:
        """Split plain ``:Name: value`` text into leading lines and ``(name, value lines)`` pairs.

        Lines following a field continue its value.
        """
        preamble: list[str] = []
        fields: list[tuple[str, list[str]]] = []
        for line in text.splitlines():
            m = _RE_PLAIN_FIELD.match(line)
            if m:
                fields.append((m.group(1), [m.group(2) or ""]))
            elif fields:
                fields[-1][1].append(line.strip())
            else:
                preamble.append(line)
        return preamble, fields

    @staticmethod
    def field(name: str, lines: list[str]) -> list[str]:
        """Return an RST field; a multi-line value becomes a line block."""
        while len(lines) > 1 and not lines[-1]:
            lines = lines[:-1]
        name = RstUtils.escape(name)
        if len(lines) == 1:
            return [f":{name}: {RstUtils.paragraph(lines[0])}".rstrip()]
        return [f":{name}:"] + [f"   {line}" for line in RstUtils.plain_block("\n".join(lines))]

    @staticmethod
    def field_block(text: str) -> list[str]:
        """Return plain ``:Name: value`` text as an RST field list with escaped values.

        Lines before the first field are rendered as :meth:`plain_block`.
        """
        preamble, fields = RstUtils._split_fields(text)
        out = RstUtils.plain_block("\n".join(preamble))
        if out and fields:
            out.append("")
        for name, lines in fields:
            out += RstUtils.field(name, lines)
        return out

    @staticmethod
    def _step_table(steps: dict[int, dict[str, list[str]]]) -> list[str]:
        """Return ``Step <n> <part>`` field values as a list-table with escaped cells."""
        out = [".. list-table:: Test steps", "   :header-rows: 1", "", "   * - #"]
        out += [f"     - {column.capitalize()}" for column in _STEP_COLUMNS]
        for number, parts in steps.items():
            out.append(f"   * - {number}")
            for column in _STEP_COLUMNS:
                cell = RstUtils.paragraph(" ".join(line for line in parts.get(column, []) if line))
                out.append(f"     - {cell}".rstrip())
        return out

    @staticmethod
    def test_case_block(text: str) -> list[str]:
        """Return test_case_coverage text as a field list per test case.

        Each ``:Test case:`` field becomes a bold heading; test cases are
        separated by a horizontal rule. ``:Step <n> <part>:`` fields become a
        step table.
        """
        preamble, fields = RstUtils._split_fields(text)
        out = RstUtils.plain_block("\n".join(preamble))
        steps: dict[int, dict[str, list[str]]] = {}
        in_field_list = False
        first = True

        def gap() -> None:
            if out and out[-1]:
                out.append("")

        def flush_steps() -> None:
            nonlocal in_field_list
            if steps:
                gap()
                out.extend(RstUtils._step_table(steps))
                steps.clear()
                in_field_list = False

        for name, lines in fields:
            step = _RE_STEP_FIELD.match(name)
            if step:
                steps.setdefault(int(step.group(1)), {})[step.group(2)] = lines
                continue
            flush_steps()
            if name == _TEST_CASE_FIELD:
                if not first:
                    gap()
                    out.extend([".. raw:: html", "", "   <hr>"])
                heading = RstUtils.escape(" ".join(lines).strip())
                if heading:
                    gap()
                    out.append(f"**{heading}**")
                in_field_list = False
                first = False
                continue
            if not in_field_list:
                gap()
            out.extend(RstUtils.field(name, lines))
            in_field_list = True
        flush_steps()
        return out

    @staticmethod
    def description(item: Item) -> list:
        """Return RST lines for the description text of *item*.

        TRLC requirement text is authored RST and is emitted as-is. GoogleTest
        and test_case_coverage text is plain ``:Name: value`` data and becomes
        a field list. Text of every other item is plain data and is escaped.
        """
        text = item.text or ""
        if isinstance(item, Requirement) and item.framework == "TRLC":
            return text.splitlines()
        if isinstance(item, Activity) and item.framework == _TEST_CASE_COVERAGE:
            return RstUtils.test_case_block(text)
        if isinstance(item, Activity) and item.framework == "GoogleTest":
            return RstUtils.field_block(text)
        return RstUtils.plain_block(text)

    @staticmethod
    def heading(text: str, char: str, overline: bool = False) -> list:
        """Return a list of RST lines that form a section heading.

        The caller is responsible for appending a blank string after the
        returned lines to satisfy RST's required blank line.

        Args:
            text: The plain heading text; it is escaped here.
            char: The underline (and overline, if *overline* is ``True``)
                character (e.g. ``"="``, ``"-"``, ``"~"``).
            overline: When ``True`` an overline of the same character is
                added above the heading text.

        Returns:
            A list of 2 lines (underline only) or 3 lines (with overline).
            No trailing blank line is included.
        """
        text = RstUtils.escape(text)
        line = char * len(text)
        if overline:
            return [line, text, line]
        return [text, line]


class ItemNaming:
    """Helpers for generating Sphinx labels and human-readable strings for
    LOBSTER items."""

    @staticmethod
    def item_label(item: Item) -> str:
        """Return the Sphinx cross-reference label for a tracing item.

        The label is stable as long as the item's hash does not change.

        Args:
            item: Any LOBSTER :class:`~lobster.common.items.Item`.

        Returns:
            A string of the form ``"lobster-item-<hash>"``.
        """
        return "lobster-item-" + item.tag.hash()

    @staticmethod
    def level_label(level_name: str) -> str:
        """Return the Sphinx cross-reference label for a level section.

        Args:
            level_name: The human-readable level name
                (e.g. ``"System Requirements"``).

        Returns:
            A slug of the form ``"lobster-level-system-requirements"``.
        """
        return "lobster-level-" + level_name.replace(" ", "-").lower()

    @staticmethod
    def level_anchor(level_name: str) -> str:
        """Return the HTML id Sphinx gives the section labelled by :meth:`level_label`."""
        return make_id(ItemNaming.level_label(level_name))

    @staticmethod
    def level_page_name(level_name: str) -> str:
        """Return a filesystem-safe page stem (no file extension) for a level.

        All non-alphanumeric characters are replaced by underscores;
        consecutive underscores are collapsed; leading and trailing
        underscores are stripped.

        Args:
            level_name: The human-readable level name.

        Returns:
            A lowercase, underscore-separated identifier suitable for use as
            a filename stem (e.g. ``"system_requirements"``).
        """
        safe = level_name.lower()
        for ch in (" ", "-", "/", "\\", "(", ")", ",", "."):
            safe = safe.replace(ch, "_")
        while "__" in safe:
            safe = safe.replace("__", "_")
        return safe.strip("_") or "level"

    @staticmethod
    def item_kind_str(item: Item) -> str:
        """Return a human-readable kind label for a LOBSTER item.

        Combines the item's framework or language with its kind, e.g.
        ``"TRLC Requirement"`` or ``"Python Function"``. Test cases from
        test_case_coverage are plain ``"Test case"``.

        Args:
            item: Any LOBSTER :class:`~lobster.common.items.Item`.

        Returns:
            A capitalised kind string.
        """
        if isinstance(item, Requirement):
            return f"{item.framework} {item.kind.capitalize()}"
        if isinstance(item, Implementation):
            return f"{item.language} {item.kind.capitalize()}"
        assert isinstance(item, Activity)
        if item.framework == _TEST_CASE_COVERAGE:
            return "Test case"
        return f"{item.framework} {item.kind.capitalize()}"

    @staticmethod
    def location_link(location, source_root: str = "") -> str:
        """Convert a LOBSTER location to an RST anonymous hyperlink or plain text.

        Produces a clickable `` `text <url>`__ `` for GitHub and Codebeamer
        references, and for file references when *source_root* is set. A file
        reference is an inline literal without one, and for files of another
        module or generated by Bazel.

        Args:
            location: A LOBSTER location object.
            source_root: Optional URL prefix prepended to plain
                :class:`~lobster.common.location.File_Reference` paths.

        Returns:
            An RST inline hyperlink, literal or escaped text.
        """
        e = RstUtils.escape

        if isinstance(location, Void_Reference):
            return "unknown location"

        # lobster-trace: UseCases.Item_GitHub_Source
        # lobster-trace: rst_req.RST_Source_Root_Prefix
        if isinstance(location, File_Reference):
            if not location.filename:
                return "unknown location"
            if not source_root or location.filename.startswith(("external/", "bazel-out/")):
                text = location.to_string()
                return e(text) if "`" in text else f"``{text}``"
            # plain=1: GitHub ignores the line anchor on a rendered .rst or .md file.
            href = f"{source_root}{quote(location.filename)}?plain=1"
            if location.line:
                href += f"#L{location.line}"
            return f"`{e(location.to_string())} <{href}>`__"

        # lobster-trace: UseCases.Item_GitHub_Source
        if isinstance(location, Github_Reference):
            url = f"{location.gh_root}/blob/{location.commit}/{location.filename}"
            if location.line:
                url += f"#L{location.line}"
            return f"`{e(location.to_string())} <{url}>`__"

        # lobster-trace: UseCases.Show_codebeamer_links
        # lobster-trace: rst_req.RST_Clickable_Codebeamer_Item
        # lobster-trace: rst_req.RST_Codebeamer_Item_Name
        if isinstance(location, Codebeamer_Reference):
            url = f"{location.cb_root}/issue/{location.item}"
            if location.version:
                url += f"?version={location.version}"
            return f"`{e(location.to_string())} <{url}>`__"

        return e(str(location))


class TracingClassifier:
    """Classify tracing messages and map tracing status to sphinx-design CSS classes."""

    #: Mapping from :attr:`~lobster.common.items.Tracing_Status` name to
    #: sphinx-design colour name.
    STATUS_COLORS: Dict[str, str] = {
        "OK": "success",
        "JUSTIFIED": "success",
        "PARTIAL": "warning",
        "MISSING": "danger",
        "ERROR": "danger",
    }

    #: sphinx-design badge colour per status: outline for the quiet OK states, and
    #: outline against solid red tells a gap (MISSING) from a broken trace (ERROR).
    STATUS_BADGES: Dict[str, str] = {
        "OK": "success-line",
        "JUSTIFIED": "success-line",
        "PARTIAL": "warning",
        "MISSING": "danger-line",
        "ERROR": "danger",
    }

    @staticmethod
    def is_ok(item: Item) -> bool:
        """Return whether *item* counts as covered (``OK`` or ``JUSTIFIED``)."""
        return item.tracing_status in (Tracing_Status.OK, Tracing_Status.JUSTIFIED)

    @classmethod
    def status_badge(cls, status_name: str) -> str:
        """Return the sphinx-design badge role showing a tracing status."""
        return f":bdg-{cls.STATUS_BADGES.get(status_name, 'muted-line')}:`{status_name}`"

    @staticmethod
    def coverage_color(ok: int, items: int) -> Optional[str]:
        """Return the sphinx-design colour of a coverage figure, ``None`` when nothing is missing.

        Args:
            ok: Number of items that are ``OK`` or ``JUSTIFIED``.
            items: Number of items.
        """
        if items == 0 or ok >= items:
            return None
        return "danger" if ok == 0 else "warning"

    @classmethod
    def coverage_badge(cls, text: str, ok: int, items: int, quiet: bool = False) -> str:
        """Return a badge role showing *text*, coloured by how much of the level is covered.

        Args:
            text: The badge text.
            ok: Number of items that are ``OK`` or ``JUSTIFIED``.
            items: Number of items.
            quiet: Return plain *text* when nothing is missing.
        """
        color = cls.coverage_color(ok, items)
        if color:
            return f":bdg-{color}:`{text}`"
        return text if quiet else f":bdg-success-line:`{text}`"

    @staticmethod
    def categorize(messages: list) -> tuple:
        """Split issue messages into downward, upward, and general buckets.

        Inspects each message's text to decide whether it describes a problem
        with a downward tracing link (traces *to* another item), an upward
        tracing link (derived *from* another item), or something else.

        .. note::
            Classification is based on substring matching against the following
            known LOBSTER message patterns:

            * Upward: ``"up reference"``, ``"missing upward"``,
              ``"upward tracing"``
            * Downward: ``"down reference"``, ``"missing downward"``,
              ``"missing reference to"``, ``"tracing destination"``,
              ``"unknown tracing target"``, ``"downward tracing"``
            * General: everything else

            If upstream message wording changes, update both this method and
            its tests.

        Args:
            messages: A list of raw tracing-issue message strings.

        Returns:
            A 3-tuple ``(down_msgs, up_msgs, general_msgs)`` where each
            element is a list of message strings.
        """
        down, up, general = [], [], []
        for msg in messages:
            ml = msg.lower()
            if "up reference" in ml or "missing upward" in ml or "upward tracing" in ml:
                up.append(msg)
            elif "down reference" in ml or "missing downward" in ml or "missing reference to" in ml:
                down.append(msg)
            elif "tracing destination" in ml or "unknown tracing target" in ml or "downward tracing" in ml:
                down.append(msg)
            else:
                general.append(msg)
        return down, up, general

    @staticmethod
    def issue_tag(msg: str) -> str:
        """Return a concise human-readable label for a tracing issue message.

        Transforms verbose internal messages into short display labels, e.g.
        ``"missing reference to Verification Test"`` becomes
        ``"no trace to: Verification Test"``.

        Args:
            msg: A raw tracing-issue message string.

        Returns:
            A short descriptive label, or the original message (RST-escaped)
            if no known pattern matches.
        """
        ml = msg.lower()
        e = RstUtils.escape
        if "version" in ml and "expected" in ml:
            return "version mismatch"
        if "unknown tracing target" in ml:
            target = msg.split("unknown tracing target ", 1)[-1]
            return f"unknown target: {e(target)}"
        if "missing up reference" in ml:
            return "no upward trace"
        if "missing reference to " in ml:
            target = msg.split("missing reference to ", 1)[-1]
            return f"no trace to: {e(target)}"
        if "missing down reference" in ml:
            return "no downward trace"
        return e(msg)

    @classmethod
    def card_header_class(cls, status_name: str) -> str:
        """Return the sphinx-design CSS classes for a dropdown title.

        The text class is ``sd-bg-text-<colour>``, which themes that tint the
        title (pydata) and themes that fill it both pair with the background.

        Args:
            status_name: The ``name`` attribute of a
                :class:`~lobster.common.items.Tracing_Status` member
                (e.g. ``"OK"``, ``"MISSING"``).

        Returns:
            A space-separated string of sphinx-design CSS classes.
            Falls back to the ``secondary`` colour for unknown values.
        """
        color = cls.STATUS_COLORS.get(status_name, "secondary")
        return f"sd-bg-{color} sd-bg-text-{color}"

    @staticmethod
    def issue_card_class(status_name: str) -> str:
        """Return the classes of the card listing an item's issues.

        Args:
            status_name: The ``name`` attribute of a tracing status.

        Returns:
            ``"lobster-issue-card lobster-issue-<status>"`` with the status in lower case.
        """
        return f"lobster-issue-card lobster-issue-{status_name.lower()}"

    @staticmethod
    def card_container_class(status_name: str) -> str:
        """Return the hook classes on a dropdown for themes to style.

        Args:
            status_name: The ``name`` attribute of a tracing status.

        Returns:
            ``"lobster-item lobster-status-<status>"`` with the status in lower case.
        """
        return f"lobster-item lobster-status-{status_name.lower()}"


class PolicyDiagramBuilder:
    """Build the tracing-policy diagrams as inline SVG.

    The SVG comes from :func:`lobster.common.policy_graph.render_svg`, as in the
    HTML report, so no Graphviz is needed. Each node links to its level. Levels
    that trace to each other form one diagram, so unrelated chains (such as
    requirements and safety analysis) are drawn apart; levels without any
    tracing share the last diagram.
    """

    @staticmethod
    def chains(report: Report) -> list:
        """Return the level names of each diagram, in report order."""
        parent = {name: name for name in report.config}

        def find(name: str) -> str:
            while parent[name] != name:
                parent[name] = parent[parent[name]]
                name = parent[name]
            return name

        for level in report.config.values():
            for target in level.traces:
                if target in parent:
                    parent[find(target)] = find(level.name)

        groups: Dict[str, list] = {}
        for name in report.config:
            groups.setdefault(find(name), []).append(name)
        chains = [g for g in groups.values() if len(g) > 1]
        alone = [g[0] for g in groups.values() if len(g) == 1]
        return chains + ([alone] if alone else [])

    @classmethod
    def build(cls, report: Report, href_for: Callable[[str], str]) -> list:
        """Return RST lines embedding the tracing-policy diagrams.

        Args:
            report: The loaded LOBSTER report whose ``config`` provides level
                names, kinds, and tracing relationships.
            href_for: ``(level_name) -> href`` of the level's section or page.

        Returns:
            A list of RST lines ending with a blank string.
        """
        # lobster-trace: rst_req.RST_Report_Tracing_Policy_Diagram
        out = []
        for names in cls.chains(report):
            nodes = []
            edges = []
            for name in names:
                level = report.config[name]
                data = report.coverage[name]
                nodes.append(
                    PolicyNode(
                        identifier=name,
                        label=name,
                        href=href_for(name),
                        detail=f"{level.kind.capitalize()} · {data.ok}/{data.items} OK",
                        ratio=data.coverage,
                    )
                )
                # Configs say what a level traces up to; the diagram shows tracing down.
                edges += [PolicyEdge(source=target, target=name) for target in level.traces]

            svg = render_svg(nodes, edges)
            svg = ['<div class="lobster-policy" style="overflow-x: auto">'] + svg.splitlines() + ["</div>"]
            out += [".. raw:: html", ""] + [f"   {line}".rstrip() for line in svg] + [""]
        return out
