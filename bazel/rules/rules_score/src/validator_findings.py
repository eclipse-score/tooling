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

"""Generate a findings index from validator specification tables."""

import argparse
import re
from dataclasses import dataclass
from pathlib import Path

_TABLE_COLUMNS = 2
_MIN_TABLE_ROWS = 3


@dataclass(frozen=True)
class Finding:
    """A documented validator finding."""

    specification: str
    trigger: str
    code: str | None


def _cells(line: str, path: Path) -> list[str]:
    cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line.strip().strip("|"))]
    if len(cells) != _TABLE_COLUMNS or not all(cells):
        raise ValueError(f"{path}: expected two non-empty table cells: {line}")
    return cells


def read_findings(path: Path) -> list[Finding]:
    """Read the Failure Cases tables of one specification."""
    text = path.read_text(encoding="utf-8")
    heading = re.search(r"^## Failure Cases[ \t]*$", text, re.MULTILINE)
    if heading is None:
        raise ValueError(f"{path}: missing Failure Cases section")

    section = text[heading.end() :]
    next_heading = re.search(r"^#{1,2} ", section, re.MULTILINE)
    if next_heading is not None:
        section = section[: next_heading.start()]

    tables: list[list[str]] = []
    previous_was_row = False
    for line in section.splitlines():
        is_row = line.strip().startswith("|")
        if is_row and not previous_was_row:
            tables.append([])
        if is_row:
            tables[-1].append(line)
        previous_was_row = is_row
    if not tables:
        raise ValueError(f"{path}: Failure Cases must contain a table with entries")

    findings = []
    for rows in tables:
        findings.extend(_read_table(rows, path))
    return findings


def _read_table(rows: list[str], path: Path) -> list[Finding]:
    if len(rows) < _MIN_TABLE_ROWS:
        raise ValueError(f"{path}: Failure Cases must contain a table with entries")

    header = _cells(rows[0], path)
    if header not in (["Failure case", "Validation rule"], ["Failure case", "Finding"]):
        raise ValueError(f"{path}: unexpected Failure Cases header: {header}")
    if not all(re.fullmatch(r":?-{3,}:?", cell) for cell in _cells(rows[1], path)):
        raise ValueError(f"{path}: invalid Failure Cases table separator")

    findings = []
    for row in rows[2:]:
        trigger, detail = _cells(row, path)
        code = None
        if header[1] == "Finding":
            match = re.fullmatch(r"`([A-Za-z][A-Za-z0-9_]*)`", detail)
            if match is None:
                raise ValueError(f"{path}: invalid finding code: {detail}")
            code = match.group(1)
        findings.append(Finding(path.name, trigger, code))
    return findings


def render_findings(paths: list[Path]) -> str:
    """Render a linked index of documented findings."""
    findings = [finding for path in sorted(paths) for finding in read_findings(path)]
    if not findings:
        raise ValueError("no Failure Cases found in validator specifications")

    lines = [
        "# Validator Findings",
        "",
        "Find the condition reported by a validator. A dash means the diagnostic has no named finding code.",
        "",
        "| Finding | Validator | Trigger |",
        "| --- | --- | --- |",
    ]
    for finding in findings:
        title = Path(finding.specification).stem.replace("_", " ").title()
        docname = f"/development/validator_specs/{Path(finding.specification).stem}"
        link = f"{{doc}}`{title} <{docname}>`"
        code = f"`{finding.code}`" if finding.code else "-"
        lines.append(f"| {code} | {link} | {finding.trigger} |")
    return "\n".join(lines) + "\n"


def main() -> None:
    """Generate the index from specification files."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("specifications", nargs="+", type=Path)
    args = parser.parse_args()
    args.output.write_text(render_findings(args.specifications), encoding="utf-8")


if __name__ == "__main__":
    main()
