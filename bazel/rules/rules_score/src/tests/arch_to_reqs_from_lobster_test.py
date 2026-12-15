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
"""Tests for arch_to_reqs_from_lobster."""

import tempfile
import unittest
from pathlib import Path

from arch_to_reqs_from_lobster import build_architecture_item, extract_requirement_tags
from lobster.common.errors import Message_Handler
from lobster.common.io import lobster_read, lobster_write
from lobster.common.items import Implementation, Requirement, Tracing_Tag
from lobster.common.location import File_Reference


def _requirement(tag: str) -> Requirement:
    namespace, rest = tag.split(" ", 1)
    return Requirement(
        tag=Tracing_Tag.from_text(namespace, rest),
        location=File_Reference("reqs.trlc", line=1),
        framework="TRLC",
        kind="CompReq",
        name=rest.split("@")[0],
    )


def _write_requirements(directory: Path, name: str, tags: list[str]) -> str:
    path = directory / name
    with path.open("w", encoding="utf-8") as f:
        lobster_write(f, Requirement, "test", [_requirement(tag) for tag in tags])
    return str(path)


class TestArchToReqs(unittest.TestCase):
    """Tests for extract_requirement_tags and build_architecture_item."""

    def test_tags_of_several_files_are_unique_and_sorted(self) -> None:
        """Given overlapping requirement files / When extracted / Then each tag appears once, sorted, versions kept."""
        with tempfile.TemporaryDirectory() as directory:
            files = [
                _write_requirements(Path(directory), "a.lobster", ["req Pkg.B@2", "req Pkg.A@1"]),
                _write_requirements(Path(directory), "b.lobster", ["req Pkg.A@1", "req Pkg.C@1"]),
            ]
            tags = extract_requirement_tags(files)

        self.assertEqual([str(tag) for tag in tags], ["req Pkg.A@1", "req Pkg.B@2", "req Pkg.C@1"])

    def test_architecture_item_references_the_requirements(self) -> None:
        """Given requirement tags / When the item is written and read / Then one Architecture item traces them."""
        tags = [Tracing_Tag.from_text("req", "Pkg.A@1"), Tracing_Tag.from_text("req", "Pkg.B@2")]
        item = build_architecture_item("//pkg:component", "pkg/BUILD", tags)

        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "architecture.lobster"
            with path.open("w", encoding="utf-8") as f:
                lobster_write(f, Implementation, "score_arch_to_lobster", [item])
            items: dict = {}
            lobster_read(Message_Handler(), str(path), "Architecture", items)

        self.assertEqual(list(items), ["arch //pkg:component"])
        loaded = items["arch //pkg:component"]
        self.assertEqual(loaded.language, "Bazel")
        self.assertEqual(loaded.kind, "Architecture")
        self.assertEqual(loaded.name, "//pkg:component")
        self.assertEqual(loaded.location.filename, "pkg/BUILD")
        self.assertEqual(loaded.location.line, 1)
        self.assertEqual([str(tag) for tag in loaded.unresolved_references], ["req Pkg.A@1", "req Pkg.B@2"])

    def test_unreadable_file_exits(self) -> None:
        """Given a missing file / When extracted / Then the tool exits naming the file."""
        with self.assertRaises(SystemExit) as raised:
            extract_requirement_tags(["/nonexistent/reqs.lobster"])
        self.assertIn("/nonexistent/reqs.lobster", str(raised.exception))


if __name__ == "__main__":
    unittest.main()
