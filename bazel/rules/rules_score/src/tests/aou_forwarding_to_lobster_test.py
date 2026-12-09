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
"""Tests for aou_forwarding_to_lobster."""

import os
import tempfile
import unittest

import yaml
from aou_forwarding_to_lobster import (
    ForwardingEntry,
    build_forwarded_markers,
    filter_forwarded_aous,
    load_lobster_items,
    parse_forwarding_yaml,
)
from lobster.common.io import lobster_write
from lobster.common.items import Requirement, Tracing_Tag
from lobster.common.location import File_Reference, Void_Reference


def _req(tag: str, name: str) -> Requirement:
    """Build a minimal Requirement item with the given 'req Pkg.Name[@ver]' tag."""
    namespace, rest = tag.split(" ", 1)
    return Requirement(
        tag=Tracing_Tag.from_text(namespace, rest),
        location=Void_Reference(),
        framework="TRLC",
        kind="AoU",
        name=name,
    )


class TestParseForwardingYaml(unittest.TestCase):
    """Tests for parse_forwarding_yaml."""

    def _write_yaml(self, data: dict) -> str:
        with tempfile.NamedTemporaryFile(mode="w", suffix=".yaml", delete=False) as f:
            yaml.dump(data, f)
        self.addCleanup(os.unlink, f.name)
        return f.name

    def test_valid_yaml(self) -> None:
        path = self._write_yaml(
            {
                "forwarded_aous": [
                    {"aou_id": "Pkg.AoU1@1", "justification": "reason"},
                ]
            }
        )
        result = parse_forwarding_yaml(path)
        self.assertEqual(len(result), 1)
        self.assertEqual(result[0].aou_id, "Pkg.AoU1@1")
        self.assertEqual(result[0].justification, "reason")

    def test_missing_forwarded_aous_key(self) -> None:
        path = self._write_yaml({"wrong_key": []})
        with self.assertRaises(SystemExit):
            parse_forwarding_yaml(path)

    def test_missing_aou_id(self) -> None:
        path = self._write_yaml({"forwarded_aous": [{"justification": "r"}]})
        with self.assertRaises(SystemExit):
            parse_forwarding_yaml(path)

    def test_missing_justification(self) -> None:
        path = self._write_yaml({"forwarded_aous": [{"aou_id": "Foo.Bar"}]})
        with self.assertRaises(SystemExit):
            parse_forwarding_yaml(path)

    def test_non_string_justification_is_rejected(self) -> None:
        for justification in (42, 0, False, ["a"], []):
            with self.subTest(justification=justification):
                path = self._write_yaml({"forwarded_aous": [{"aou_id": "Pkg.AoU1@1", "justification": justification}]})
                with self.assertRaises(SystemExit) as ctx:
                    parse_forwarding_yaml(path)
                self.assertIn("'justification' must be a string", str(ctx.exception))

    def test_multiple_entries(self) -> None:
        path = self._write_yaml(
            {
                "forwarded_aous": [
                    {"aou_id": "A.B@1", "justification": "r1"},
                    {"aou_id": "C.D@2", "justification": "r2"},
                ]
            }
        )
        result = parse_forwarding_yaml(path)
        self.assertEqual(len(result), 2)

    def test_unversioned_aou_id_is_rejected(self) -> None:
        path = self._write_yaml({"forwarded_aous": [{"aou_id": "Pkg.AoU1", "justification": "r"}]})
        with self.assertRaises(SystemExit) as ctx:
            parse_forwarding_yaml(path)
        self.assertIn("must name the AoU version", str(ctx.exception))

    def test_non_numeric_version_is_rejected(self) -> None:
        path = self._write_yaml({"forwarded_aous": [{"aou_id": "Pkg.AoU1@x", "justification": "r"}]})
        with self.assertRaises(SystemExit):
            parse_forwarding_yaml(path)

    def test_duplicate_aou_id_is_rejected(self) -> None:
        path = self._write_yaml(
            {
                "forwarded_aous": [
                    {"aou_id": "Pkg.AoU1@1", "justification": "r1"},
                    {"aou_id": "Pkg.AoU1@1", "justification": "r2"},
                ]
            }
        )
        with self.assertRaises(SystemExit) as ctx:
            parse_forwarding_yaml(path)
        self.assertIn("'Pkg.AoU1@1' is listed in entries 0 and 1", str(ctx.exception))

    def test_entry_lines_are_recorded(self) -> None:
        with tempfile.NamedTemporaryFile(mode="w", suffix=".yaml", delete=False) as f:
            f.write(
                "# comment\n"
                "forwarded_aous:\n"
                "  - aou_id: A.B@1\n"
                "    justification: r1\n"
                "  - aou_id: C.D@1\n"
                "    justification: r2\n"
            )
        self.addCleanup(os.unlink, f.name)
        self.assertEqual([e.line for e in parse_forwarding_yaml(f.name)], [3, 5])


class TestLoadLobsterItems(unittest.TestCase):
    """Tests for load_lobster_items."""

    def _write_lobster(self, tags: list[str]) -> str:
        items = [_req(tag, tag.split(" ", 1)[1].split("@")[0]) for tag in tags]
        fd, path = tempfile.mkstemp(suffix=".lobster")
        self.addCleanup(os.unlink, path)
        with os.fdopen(fd, "w") as f:
            lobster_write(f, Requirement, "test", items)
        return path

    def test_loads_items(self) -> None:
        path = self._write_lobster(["req Pkg.AoU1", "req Pkg.AoU2"])
        loaded = load_lobster_items([path])
        self.assertEqual(len(loaded), 2)
        self.assertEqual(str(loaded[0].tag), "req Pkg.AoU1")

    def test_multiple_files(self) -> None:
        path1 = self._write_lobster(["req A.B"])
        path2 = self._write_lobster(["req C.D"])
        loaded = load_lobster_items([path1, path2])
        self.assertEqual(len(loaded), 2)

    def test_empty_data(self) -> None:
        path = self._write_lobster([])
        loaded = load_lobster_items([path])
        self.assertEqual(loaded, [])


class TestFilterForwardedAous(unittest.TestCase):
    """Tests for filter_forwarded_aous."""

    def test_filters_correctly(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1"), _req("req Pkg.AoU2@1", "AoU2")]
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason")]
        filtered = filter_forwarded_aous(entries, items)
        self.assertEqual(len(filtered), 1)
        self.assertEqual(str(filtered[0].tag), "req Pkg.AoU1@1")

    def test_multiple_filters(self) -> None:
        items = [
            _req("req A.B@1", "B"),
            _req("req C.D@1", "D"),
            _req("req E.F@1", "F"),
        ]
        entries = [
            ForwardingEntry("A.B@1", "r1"),
            ForwardingEntry("E.F@1", "r2"),
        ]
        filtered = filter_forwarded_aous(entries, items)
        self.assertEqual(len(filtered), 2)

    def test_nonexistent_aou_id_raises(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        entries = [ForwardingEntry("NonExistent.Foo@1", "reason")]
        with self.assertRaises(SystemExit):
            filter_forwarded_aous(entries, items)

    def test_no_received_items_raises(self) -> None:
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason")]
        with self.assertRaises(SystemExit) as ctx:
            filter_forwarded_aous(entries, [])
        self.assertIn("Available IDs: (none)", str(ctx.exception))

    def test_no_entries_and_no_items_is_fine(self) -> None:
        self.assertEqual(filter_forwarded_aous([], []), [])

    def test_version_mismatch_raises_with_hint(self) -> None:
        items = [_req("req Pkg.AoU1@2", "AoU1")]
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason")]
        with self.assertRaises(SystemExit) as ctx:
            filter_forwarded_aous(entries, items)
        self.assertIn("received version(s): 2", str(ctx.exception))

    def test_version_mismatch_hint_lists_all_received_versions(self) -> None:
        items = [_req("req Pkg.AoU1@2", "AoU1"), _req("req Pkg.AoU1@3", "AoU1")]
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason")]
        with self.assertRaises(SystemExit) as ctx:
            filter_forwarded_aous(entries, items)
        self.assertIn("received version(s): 2, 3", str(ctx.exception))

    def test_duplicate_identical_item_matches_once(self) -> None:
        items = [
            _req("req Pkg.AoU1@1", "AoU1"),
            _req("req Pkg.AoU1@1", "AoU1"),
        ]
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason")]
        filtered = filter_forwarded_aous(entries, items)
        self.assertEqual(len(filtered), 1)


class TestBuildForwardedMarkers(unittest.TestCase):
    """Tests for build_forwarded_markers."""

    def test_builds_one_marker_per_entry(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1"), _req("req Pkg.AoU2@1", "AoU2")]
        entries = [
            ForwardingEntry("Pkg.AoU1@1", "reason 1"),
            ForwardingEntry("Pkg.AoU2@1", "reason 2"),
        ]
        markers = build_forwarded_markers(entries, items, "aou_forwarding.yaml")
        self.assertEqual(len(markers), 2)

    def test_marker_has_distinct_tag_and_refs_original(self) -> None:
        """The marker's tag must not collide with the original item's tag
        (so it can coexist with the "Received AoUs" level in the same
        report), but its refs must point at the original tag."""
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason")]
        markers = build_forwarded_markers(entries, items, "aou_forwarding.yaml")
        marker = markers[0]
        self.assertEqual(str(marker.tag), "req Pkg.AoU1__forwarded")
        self.assertEqual(
            [str(ref) for ref in marker.unresolved_references],
            ["req Pkg.AoU1@1"],
        )

    def test_marker_tag_survives_lobster_round_trip(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        markers = build_forwarded_markers([ForwardingEntry("Pkg.AoU1@1", "reason")], items, "aou_forwarding.yaml")
        reread = Tracing_Tag.from_json(str(markers[0].tag))
        self.assertEqual(reread.tag, "Pkg.AoU1__forwarded")
        self.assertIsNone(reread.version)

    def test_marker_uses_justification_as_text(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        entries = [ForwardingEntry("Pkg.AoU1@1", "must be handled downstream")]
        markers = build_forwarded_markers(entries, items, "aou_forwarding.yaml")
        self.assertEqual(markers[0].text, "must be handled downstream")

    def test_marker_kind_and_framework(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason")]
        markers = build_forwarded_markers(entries, items, "aou_forwarding.yaml")
        self.assertEqual(markers[0].kind, "ForwardedAoU")
        self.assertEqual(markers[0].framework, "AoUForwarding")

    def test_marker_location_uses_yaml_path_and_entry_line(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        entries = [ForwardingEntry("Pkg.AoU1@1", "reason", line=7)]
        markers = build_forwarded_markers(entries, items, "some/path/aou_forwarding.yaml")
        location = markers[0].location
        assert isinstance(location, File_Reference)
        self.assertEqual(location.filename, "some/path/aou_forwarding.yaml")
        self.assertEqual(location.line, 7)

    def test_nonexistent_aou_id_raises(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        entries = [ForwardingEntry("NonExistent.Foo@1", "reason")]
        with self.assertRaises(SystemExit):
            build_forwarded_markers(entries, items, "aou_forwarding.yaml")

    def test_empty_entries_produces_no_markers(self) -> None:
        items = [_req("req Pkg.AoU1@1", "AoU1")]
        markers = build_forwarded_markers([], items, "aou_forwarding.yaml")
        self.assertEqual(markers, [])
