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
"""Unit tests for the unit page "Tests" section renderer."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import unit_tests_page as page

from test_case_coverage.compute_lock import TestRecord
from test_case_coverage.read_gtest_lobster import read_gtest_lobster


def _item(uid: str, refs: list[str], text: str | None) -> dict:
    return {
        "tag": f"gtest {uid}",
        "location": {"kind": "void"},
        "name": uid,
        "messages": [],
        "just_up": [],
        "just_down": [],
        "just_global": [],
        "refs": [f"req {ref}" for ref in refs],
        "framework": "GoogleTest",
        "kind": "test",
        "text": text,
        "status": "ok",
    }


_ITEMS = [
    _item("Foo:Spec", ["Comp.REQ_1"], ":Test-spec: //unit_1:spec"),
    _item(
        "Foo:GetNumber",
        ["Comp.REQ_1", "Comp.REQ_2"],
        ":Given: a *Foo*\n:When: GetNumber is called\n:Then: it returns 42",
    ),
    _item("Foo:NoWhen", ["Comp.REQ_2"], ":Given: g\n:Then: t"),
    _item("Foo:Bare", [], None),
]


def _write(directory: str, items: list[dict] = _ITEMS) -> Path:
    path = Path(directory) / "gtest.lobster"
    path.write_text(
        json.dumps({"schema": "lobster-act-trace", "version": 3, "generator": "lobster_gtest", "data": items}),
        encoding="utf-8",
    )
    return path


def _records() -> list[TestRecord]:
    with tempfile.TemporaryDirectory() as directory:
        return read_gtest_lobster(_write(directory), traced_only=False)


class RenderTest(unittest.TestCase):
    def _render(self) -> str:
        return page.render(_records())

    def test_dropdown_of_a_case_with_given_when_then(self):
        self.assertIn(
            ".. dropdown:: ``Foo:GetNumber``\n"
            "   :icon: beaker\n"
            "\n"
            "   **Requirements:** ``Comp.REQ_1``, ``Comp.REQ_2``\n"
            "\n"
            "   **Given:** a \\*Foo\\*\n"
            "\n"
            "   **When:** GetNumber is called\n"
            "\n"
            "   **Then:** it returns 42\n",
            self._render(),
        )

    def test_missing_part_of_given_when_then_is_left_out(self):
        self.assertIn(
            ".. dropdown:: ``Foo:NoWhen``\n"
            "   :icon: beaker\n"
            "\n"
            "   **Requirements:** ``Comp.REQ_2``\n"
            "\n"
            "   **Given:** g\n"
            "\n"
            "   **Then:** t\n",
            self._render(),
        )

    def test_dropdown_of_a_case_with_specification(self):
        self.assertIn(
            ".. dropdown:: ``Foo:Spec``\n"
            "   :icon: beaker\n"
            "\n"
            "   **Requirements:** ``Comp.REQ_1``\n"
            "\n"
            "   **Specification:** ``//unit_1:spec``\n",
            self._render(),
        )

    def test_case_without_requirement_or_verification_shows_a_dash(self):
        self.assertIn(
            ".. dropdown:: ``Foo:Bare``\n   :icon: beaker\n\n   **Requirements:** \u2014\n",
            self._render(),
        )

    def test_dropdowns_are_separated_and_ordered_by_name(self):
        text = self._render()
        names = ["Foo:Bare", "Foo:GetNumber", "Foo:NoWhen", "Foo:Spec"]
        self.assertEqual(sorted(names, key=text.index), names)
        self.assertEqual(text.count("\n\n.. dropdown::"), 3)

    def test_no_cases(self):
        self.assertEqual(page.render([]), "No test cases.\n")


class MainTest(unittest.TestCase):
    @staticmethod
    def _run(*args: str) -> subprocess.CompletedProcess:
        # The script is run as `__main__`: it needs the import path of this test.
        env = {**os.environ, "PYTHONPATH": os.pathsep.join(sys.path)}
        return subprocess.run(
            [sys.executable, page.__file__, *args], capture_output=True, text=True, check=False, env=env
        )

    def test_writes_fragment_with_untraced_cases(self):
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory) / "tests.rst.inc"
            result = self._run("--lobster", str(_write(directory)), "--out", str(out))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(out.read_text(encoding="utf-8"), page.render(_records()))
            self.assertIn("``Foo:Bare``", out.read_text(encoding="utf-8"))

    def test_unreadable_lobster_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            result = self._run("--lobster", str(Path(directory) / "missing.lobster"), "--out", "x")
            self.assertEqual(result.returncode, 1)
            self.assertIn("Cannot parse gtest.lobster", result.stderr)


if __name__ == "__main__":
    unittest.main()
