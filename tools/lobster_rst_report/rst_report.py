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
LOBSTER RST report tool -- top-level orchestration and CLI.

This module is intentionally thin: it wires together the helpers from
:mod:`_helpers` and the builder classes from :mod:`_renderers` to produce
complete RST documents, and exposes the CLI entry-point :func:`main`.

Public API
----------
* :func:`write_rst`              -- single-page RST string
* :func:`write_rst_to_file`      -- single-page RST to file
* :func:`write_rst_pages`        -- multi-page RST dict (filename to content)
* :func:`write_rst_pages_to_dir` -- write multi-page dict to a directory
* :func:`lobster_rst_report`     -- convenience wrapper (single-page)
* :func:`lobster_rst_report_pages` -- convenience wrapper (multi-page)
* :func:`main`                   -- argparse CLI entry-point
"""

import os
import argparse
from typing import Dict, Optional, Sequence, Tuple

from lobster.common.version import LOBSTER_VERSION
from lobster.common.report import Report
from lobster.common.io import ensure_output_directory
from lobster.common.meta_data_tool_base import MetaDataToolBase
from lobster.common.exceptions import LOBSTER_Exception
from lobster.common.errors import LOBSTER_Error

from ._helpers import RstUtils, ItemNaming, PolicyDiagramBuilder
from ._renderers import (
    _KIND_ORDER,
    _build_page_map,
    LevelSectionBuilder,
    LevelSummaryBuilder,
    SummaryGridBuilder,
    CoverageGridBuilder,
    IssuesListBuilder,
    resolve_item_anchors,
    ISSUES_LABEL,
    ISSUES_PAGE,
    POLICY_PAGE,
)

_TITLE = "Traceability Report"


def _overview(report: Report, ref_fn, issues_link: Tuple[str, str]) -> list:
    """Return the RST lines of the overview: title, summary cards and coverage.

    Everything but the title is a rubric or a directive, so none of it is a
    TOC entry.

    Args:
        report: A loaded :class:`~lobster.common.report.Report` instance.
        ref_fn: ``(level_name) -> RST cross-reference`` of the level, for the table.
        issues_link: ``(link_type, target)`` the Issues card links to.
    """
    lines = RstUtils.heading(_TITLE, "#", overline=True)
    lines += ["", ".. rst-class:: lobster-meta", "", f"LOBSTER version {LOBSTER_VERSION}", ""]
    lines += SummaryGridBuilder(report).build(issues_link)
    lines += [".. rubric:: Coverage Summary", ""]
    lines += CoverageGridBuilder(report).build(ref_fn)
    return lines


# ---------------------------------------------------------------------------
# Single-page output
# ---------------------------------------------------------------------------
#
# Heading hierarchy (first appearance determines RST level):
#   overline/#  -> document title
#   =           -> tracing policy, issues and kind groups  (Requirements and Specification, ...)
#   -           -> level names  (System Requirements, ...)
#   ~           -> status groups inside a level with issues (Issues (N), OK (M))


def write_rst(report: Report, source_root: str = "") -> str:
    """Render a LOBSTER report as a single reStructuredText string.

    The document opens with the overview (summary cards and coverage table), then the
    tracing-policy diagram, then the issues table, then the full item detail for every
    level grouped by kind.  The overview parts use ``.. rubric::`` so they do not
    appear as TOC entries in the Sphinx sidebar.

    Args:
        report: A loaded :class:`~lobster.common.report.Report` instance.
        source_root: Optional URL prefix prepended to plain file-reference
            paths.

    Returns:
        The complete RST document as a string (ending with a newline).
    """

    def ref_fn(n):
        return f":ref:`{RstUtils.escape(n)} <{ItemNaming.level_label(n)}>`"

    lines = _overview(report, ref_fn, ("ref", ISSUES_LABEL))

    lines += RstUtils.heading("Tracing Policy", "=") + [""]
    lines += PolicyDiagramBuilder.build(report, lambda n: "#" + ItemNaming.level_anchor(n))

    lines += [f".. _{ISSUES_LABEL}:", ""]
    lines += RstUtils.heading("Issues", "=") + [""]
    lines += IssuesListBuilder(report).build(ref_fn) + [""]

    # Detailed content: kind groups and level sections
    items_by_level = {lv: [it for it in report.items.values() if it.level == lv] for lv in report.config}

    for kind, kind_title in _KIND_ORDER:
        levels_of_kind = [lv for lv in report.config.values() if lv.kind == kind]
        if not levels_of_kind:
            continue

        lines += RstUtils.heading(kind_title, "=")
        lines.append("")

        for level in levels_of_kind:
            lines.append(f".. _{ItemNaming.level_label(level.name)}:")
            lines.append("")
            lines += RstUtils.heading(level.name, "-")
            lines.append("")

            items = items_by_level[level.name]
            if not items:
                lines.append("No items recorded at this level.")
                lines.append("")
                continue

            lines += LevelSummaryBuilder.build(report.coverage[level.name], items)
            lines += LevelSectionBuilder(items, report, source_root, "~").build()

    return resolve_item_anchors({"": "\n".join(lines) + "\n"})[""]


def write_rst_to_file(rst_content: str, output_path: str) -> None:
    """Write RST content to *output_path*, creating parent directories as needed.

    Args:
        rst_content: The RST string to write.
        output_path: The destination file path.
    """
    ensure_output_directory(output_path)
    with open(output_path, "w", encoding="UTF-8") as fd:
        fd.write(rst_content)


# ---------------------------------------------------------------------------
# Multi-page output
# ---------------------------------------------------------------------------
#
# Heading hierarchy:
#   index.rst   -- overline/# title only; the overview parts are rubrics or
#                  directives (not in TOC); kind groups are toctree :caption:
#                  entries (not headings)
#   tracing_policy.rst, issues.rst -- = for page title
#   level pages -- = for page title, - for Issues/OK sub-sections


def write_rst_pages(report: Report, source_root: str = "") -> Dict[str, str]:
    """Render a LOBSTER report as a set of linked RST pages.

    Produces one RST file per tracing level, a ``tracing_policy.rst`` with the
    policy diagram, an ``issues.rst`` with the issues table, and an ``index.rst`` that links them together.  The index page contains
    the overview and per-kind ``.. toctree::`` directives whose ``:caption:`` entries appear in the
    Sphinx sidebar without adding clickable heading nodes.

    Args:
        report: A loaded :class:`~lobster.common.report.Report` instance.
        source_root: Optional URL prefix prepended to plain file-reference
            paths.

    Returns:
        A ``dict`` mapping filename (e.g. ``"index.rst"``,
        ``"system_requirements.rst"``) to RST content strings.
    """
    page_map = _build_page_map(report)
    coverage = report.coverage
    items_by_level = {lv: [it for it in report.items.values() if it.level == lv] for lv in report.config}

    pages = {}

    # -- Level pages --
    for level_name in report.config:
        stem = page_map[level_name]
        data = coverage[level_name]
        items = items_by_level[level_name]

        lines = []
        lines += RstUtils.heading(level_name, "=")
        lines.append("")

        if not items:
            lines.append("No items recorded at this level.")
            lines.append("")
        else:
            lines += LevelSummaryBuilder.build(data, items)
            lines += LevelSectionBuilder(items, report, source_root, "-").build()

        pages[f"{stem}.rst"] = "\n".join(lines) + "\n"

    # -- Index page --
    def ref_fn(n):
        return f":doc:`{RstUtils.escape(n)} <{page_map[n]}>`"

    lines = _overview(report, ref_fn, ("doc", ISSUES_PAGE))

    # The overview, the policy and the issues have a toctree of their own: under a kind's caption they would read
    # as part of it.
    lines += [".. toctree::", "   :hidden:", "", "   Overview <self>", f"   {POLICY_PAGE}", f"   {ISSUES_PAGE}", ""]

    # Per-kind toctrees -- :caption: shows in sidebar but doesn't create a
    # heading node, so clicking a level goes straight to that level's page
    for kind, kind_title in _KIND_ORDER:
        levels_of_kind = [lv for lv in report.config.values() if lv.kind == kind]
        if not levels_of_kind:
            continue
        lines.append(".. toctree::")
        lines.append(f"   :caption: {kind_title}")
        lines.append("   :maxdepth: 1")
        lines.append("   :hidden:")
        lines.append("")
        for lv in levels_of_kind:
            lines.append(f"   {page_map[lv.name]}")
        lines.append("")

    pages["index.rst"] = "\n".join(lines) + "\n"

    policy = RstUtils.heading("Tracing Policy", "=") + [""]
    # Sphinx does not rewrite links in raw HTML, so this assumes the `html` builder's page names.
    policy += PolicyDiagramBuilder.build(report, lambda n: f"{page_map[n]}.html")
    pages[f"{POLICY_PAGE}.rst"] = "\n".join(policy) + "\n"

    issues = RstUtils.heading("Issues", "=") + [""] + IssuesListBuilder(report).build(ref_fn) + [""]
    pages[f"{ISSUES_PAGE}.rst"] = "\n".join(issues) + "\n"

    return resolve_item_anchors(pages)


def write_rst_pages_to_dir(pages: Dict[str, str], out_dir: str) -> None:
    """Write multi-page RST output to *out_dir*, creating it if necessary.

    Args:
        pages: A ``dict`` mapping filename to RST content, as returned by
            :func:`write_rst_pages`.
        out_dir: The directory to write files into.  Created if it does not
            already exist.
    """
    os.makedirs(out_dir, exist_ok=True)
    for filename, content in pages.items():
        filepath = os.path.join(out_dir, filename)
        with open(filepath, "w", encoding="UTF-8") as fd:
            fd.write(content)


def stamped_source_root(repository_url: str, status_file: str) -> str:
    """Return the URL prefix of the files of the stamped commit.

    Args:
        repository_url: Web URL of the repository.
        status_file: Bazel status file of ``KEY value`` lines.

    Returns:
        The prefix, or "" if the status file names no commit.
    """
    with open(status_file, encoding="UTF-8") as fd:
        status = dict(line.rstrip("\n").partition(" ")[::2] for line in fd)
    commit = status.get("STABLE_GIT_COMMIT")
    if not commit:
        return ""
    return f"{repository_url.rstrip('/')}/blob/{commit}/{status.get('STABLE_GIT_PREFIX', '')}"


# ---------------------------------------------------------------------------
# CLI tool
# ---------------------------------------------------------------------------


class RstReportTool(MetaDataToolBase):
    """Argparse-based CLI tool for generating RST reports from LOBSTER data.

    Registered as the ``rst-report`` tool in the LOBSTER tool registry.
    Supports both single-page (``--out``) and multi-page (``--out-dir``) output.
    """

    def __init__(self):
        """Register the tool with its name, description, and argument parser."""
        super().__init__(
            name="rst-report",
            description="Visualise LOBSTER report as reStructuredText for Sphinx",
            official=True,
        )

        ap = self._argument_parser
        ap.add_argument(
            "lobster_report",
            nargs="?",
            default="report.lobster",
            help="path to the LOBSTER report file (default: report.lobster)",
        )

        output_group = ap.add_mutually_exclusive_group()
        output_group.add_argument(
            "--out",
            default=None,
            metavar="FILE",
            help="write single-page RST to FILE (default: lobster_report.rst)",
        )
        output_group.add_argument(
            "--out-dir",
            default=None,
            metavar="DIR",
            help="write multi-page RST to DIR (index.rst + one page per level)",
        )

        ap.add_argument(
            "--source-root",
            default="",
            help="prefix prepended to file reference URLs, e.g. a relative "
            "path from the RST output location back to the workspace root; "
            "without it, file references are plain text",
        )
        ap.add_argument(
            "--repository-url",
            default="",
            help="web URL of the repository; with --status-file, file references link to the built commit",
        )
        ap.add_argument(
            "--status-file",
            metavar="FILE",
            help="Bazel status file with STABLE_GIT_COMMIT and STABLE_GIT_PREFIX",
        )

    def _run_impl(self, options: argparse.Namespace) -> int:
        """Execute the tool with the parsed command-line options.

        Args:
            options: Parsed argument namespace from argparse.

        Returns:
            Integer exit code (0 on success).
        """
        # lobster-trace: rst_req.Missing_Lobster_File
        if not os.path.isfile(options.lobster_report):
            self._argument_parser.error(f"{options.lobster_report} is not a file")

        try:
            report = Report()
            report.load_report(options.lobster_report)
        except LOBSTER_Error as err:
            print(err)
            print(f"{self.name}: aborting due to earlier errors.")
            return 1
        except LOBSTER_Exception as err:
            err.dump()
            return 1

        source_root = options.source_root
        if options.repository_url and options.status_file:
            source_root = stamped_source_root(options.repository_url, options.status_file)

        # lobster-trace: UseCases.RST_Output
        # lobster-trace: rst_req.RST_Report_Multi_Page
        # lobster-trace: rst_req.Valid_Lobster_File_Multi_Page
        if options.out_dir is not None:
            pages = write_rst_pages(report=report, source_root=source_root)
            write_rst_pages_to_dir(pages, options.out_dir)
            print(f"LOBSTER RST report written to {options.out_dir}/ ({len(pages)} files)")
        # lobster-trace: UseCases.RST_Output
        # lobster-trace: rst_req.RST_Report_Single_Page
        # lobster-trace: rst_req.Valid_Lobster_File
        else:
            out_path = options.out if options.out is not None else "lobster_report.rst"
            rst_content = write_rst(report=report, source_root=source_root)
            write_rst_to_file(rst_content, out_path)
            print(f"LOBSTER RST report written to {out_path}")

        return 0


# ---------------------------------------------------------------------------
# Public convenience API
# ---------------------------------------------------------------------------


def lobster_rst_report(
    lobster_report_path: str,
    output_rst_path: str,
    source_root: str = "",
) -> None:
    """Generate a single-page RST report from a LOBSTER report file.

    Args:
        lobster_report_path: Path to the input ``.lobster`` report file.
        output_rst_path: Path to the output RST file to create.
        source_root: Optional URL prefix prepended to file-reference paths.
    """
    report = Report()
    report.load_report(lobster_report_path)
    write_rst_to_file(write_rst(report=report, source_root=source_root), output_rst_path)


def lobster_rst_report_pages(
    lobster_report_path: str,
    output_dir: str,
    source_root: str = "",
) -> None:
    """Generate a multi-page RST report from a LOBSTER report file.

    Args:
        lobster_report_path: Path to the input ``.lobster`` report file.
        output_dir: Directory to write RST pages into.
        source_root: Optional URL prefix prepended to file-reference paths.
    """
    report = Report()
    report.load_report(lobster_report_path)
    write_rst_pages_to_dir(
        write_rst_pages(report=report, source_root=source_root),
        output_dir,
    )


def main(args: Optional[Sequence[str]] = None) -> int:
    """Entry point for the ``lobster-rst-report`` command-line tool.

    Args:
        args: Optional list of CLI argument strings.  When ``None`` (default),
            ``sys.argv[1:]`` is used.

    Returns:
        Integer exit code (0 on success).
    """
    return RstReportTool().run(args)
