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
"""Tests for manual-analysis LOBSTER artifact generation."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from lobster.common.errors import Message_Handler
from lobster.common.io import lobster_read

from manual_analysis.lobster_generator import write_lobster_file


def _write_and_read(directory: str, *, requirements: list[str], passed: bool, results_file: str, label: str):
    output = Path(directory) / "analysis.lobster"
    write_lobster_file(requirements, passed, results_file, label, output)
    items: dict = {}
    lobster_read(Message_Handler(), str(output), "Manual Analysis", items)
    return items


class LobsterGeneratorTest(unittest.TestCase):
    def test_canonical_labels_produce_readable_distinct_tags(self) -> None:
        """Given canonical labels / When written / Then each reads back under a distinct, @-free tag."""
        cases = [
            (
                "@@//manual_analysis:received_input_pointer",
                "manualanalysis //manual_analysis:received_input_pointer",
            ),
            (
                "@@dependency+//manual_analysis:received_input_pointer",
                "manualanalysis dependency+//manual_analysis:received_input_pointer",
            ),
        ]
        for label, expected_tag in cases:
            with self.subTest(label=label), TemporaryDirectory() as directory:
                items = _write_and_read(
                    directory,
                    requirements=["REQ-1"],
                    passed=True,
                    results_file="results.json",
                    label=label,
                )
                self.assertEqual(set(items), {expected_tag})
                item = items[expected_tag]
                self.assertNotIn("@", expected_tag)
                self.assertIsNone(item.tag.version)
                self.assertIn(label, item.text)

    def test_models_manual_verification(self) -> None:
        """Given a passed analysis / When written / Then one ok activity traces the sorted requirements."""
        with TemporaryDirectory() as directory:
            items = _write_and_read(
                directory,
                requirements=["REQ-2", "REQ-1"],
                passed=True,
                results_file="manual_analysis/example/results.json",
                label="//manual_analysis/example:manual_analysis",
            )

        self.assertEqual(list(items), ["manualanalysis //manual_analysis/example:manual_analysis"])
        item = next(iter(items.values()))
        self.assertEqual(item.status, "ok")
        self.assertEqual(item.framework, "manual_analysis")
        self.assertEqual(item.kind, "Manual Analysis Run")
        self.assertEqual(item.location.filename, "manual_analysis/example/results.json")
        self.assertIsNone(item.location.line)
        self.assertIsNone(item.location.column)
        self.assertEqual([str(tag) for tag in item.unresolved_references], ["req REQ-1", "req REQ-2"])
        self.assertIn("Manual verification", item.text)

    def test_failed_verification_status(self) -> None:
        """Given a failed analysis / When written / Then the activity status is fail."""
        with TemporaryDirectory() as directory:
            items = _write_and_read(
                directory,
                requirements=["REQ-1"],
                passed=False,
                results_file="results.json",
                label="//manual_analysis/example:manual_analysis",
            )

        self.assertEqual(next(iter(items.values())).status, "fail")


if __name__ == "__main__":
    unittest.main()
