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
"""Render the test cases of a unit as an RST fragment.

The tests are read from the gtest.lobster of the unit (the output of lobster-gtest). Each
test case is a collapsed dropdown with the requirements it traces to (``lobster-tracing``)
and how it verifies them (Given/When/Then, or the ``test-spec`` it implements). It shows no
results: the page documents what the tests verify, ``bazel test`` tells whether they pass.

The instances of a parameterized or typed test share one dropdown with their count, e.g.
``Prefix/Suite:Test/*``, if all of them verify the same; if one differs, all are listed one by
one. Typed tests are recognised by the numeric index of gtest's default instance names
(``Suite/0``); a custom name generator makes them plain tests.
"""

from __future__ import annotations

import argparse
import logging
import sys
from pathlib import Path

from lobster_rst_report.gtest_instances import fold

from test_case_coverage.compute_lock import TestRecord
from test_case_coverage.read_gtest_lobster import read_gtest_lobster

logger = logging.getLogger(__name__)

_INDENT = "   "


def _escape(text: str) -> str:
    """Return `text` as plain inline RST."""
    text = " ".join(text.split())
    for char in ("\\", "*", "`", "_", "|"):
        text = text.replace(char, "\\" + char)
    return "\\" + text if text.startswith("..") else text


def _literal(text: str) -> str:
    """Return *text* as an inline literal; a backtick would end it, so it becomes ``'``."""
    return "``{}``".format(" ".join(text.split()).replace("`", "'"))


def _verification(record: TestRecord) -> tuple[tuple[str, ...], str, str, str, str]:
    """Return everything a dropdown shows besides the name."""
    return (tuple(sorted(record.lobster_traces)), record.given, record.when, record.then, record.spec_ref)


def _case(name: str, record: TestRecord, count: int) -> list[str]:
    """Return the lines of the dropdown of a test case; a case without any verification lists none."""
    requirements = ", ".join(_literal(requirement) for requirement in record.lobster_traces) or "\u2014"
    paragraphs = [f"**Instances:** {count}"] if count > 1 else []
    paragraphs.append(f"**Requirements:** {requirements}")
    paragraphs.extend(
        f"**{title}:** {_escape(text)}"
        for title, text in (("Given", record.given), ("When", record.when), ("Then", record.then))
        if text
    )
    if record.spec_ref:
        paragraphs.append(f"**Specification:** {_literal(record.spec_ref)}")

    lines = [f".. dropdown:: {_literal(name)}", _INDENT + ":icon: beaker"]
    for paragraph in paragraphs:
        lines.extend(["", _INDENT + paragraph])
    return lines


def render(records: list[TestRecord]) -> str:
    """Return the RST fragment listing the test `records`, ordered by name."""
    if not records:
        return "No test cases.\n"

    cases = sorted(fold(records, uid=lambda record: record.uid, fingerprint=_verification), key=lambda case: case.name)
    return "\n\n".join("\n".join(_case(case.name, case.representative, len(case.members))) for case in cases) + "\n"


def main() -> None:
    """Write the RST fragment listing the test cases of a gtest.lobster."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lobster", required=True, help="gtest.lobster of the unit's tests.")
    parser.add_argument("--out", required=True, help="RST fragment to write.")
    args = parser.parse_args()

    logging.basicConfig(level=logging.WARNING, format="%(levelname)s: %(message)s")
    try:
        records = read_gtest_lobster(Path(args.lobster), traced_only=False)
    except ValueError as exc:
        logger.error("%s", exc)
        sys.exit(1)

    Path(args.out).write_text(render(records), encoding="utf-8")


if __name__ == "__main__":
    main()
