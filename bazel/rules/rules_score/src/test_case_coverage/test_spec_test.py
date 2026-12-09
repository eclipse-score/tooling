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
"""Tests for test_spec.py (loading test_specification JSON manifests)."""

import json

import pytest

from test_case_coverage.compute_lock import TestSpec, TestStep, normalize_label
from test_case_coverage.test_spec import load_test_spec_manifest


def _write_spec(path, ref="//pkg:spec", aliases=("//pkg:spec.rst",), goal="goal"):
    path.write_text(
        json.dumps(
            {
                "ref": ref,
                "aliases": list(aliases),
                "goal": goal,
                "focus": "",
                "steps": [{"precondition": "", "action": "a", "expected": "e"}],
            }
        ),
        encoding="utf-8",
    )


@pytest.mark.parametrize(
    "raw, expected",
    [
        ("//pkg:spec", "//pkg:spec"),
        ("  //pkg:spec ", "//pkg:spec"),
        ("@@//pkg:spec", "//pkg:spec"),
        ("@//pkg:spec", "//pkg:spec"),
        ("//pkg/spec", "//pkg/spec:spec"),
        ("@other//pkg:spec", "@other//pkg:spec"),
    ],
)
def test_normalize_label(raw, expected):
    assert normalize_label(raw) == expected


def test_manifest_maps_ref_and_aliases(tmp_path):
    spec_json = tmp_path / "spec.test_spec.json"
    _write_spec(spec_json)
    manifest = tmp_path / "manifest.txt"
    manifest.write_text(f"{spec_json}\n\n", encoding="utf-8")

    specs = load_test_spec_manifest(manifest)

    expected = TestSpec(ref="//pkg:spec", goal="goal", steps=(TestStep(action="a", expected="e"),))
    assert specs == {"//pkg:spec": expected, "//pkg:spec.rst": expected}


def _goal(specs, ref):
    spec = specs[ref]
    assert spec is not None
    return spec.goal


def test_manifest_reference_as_written_in_test_specs_resolves(tmp_path):
    """A spec from an external repository resolves by the spelling used in test_specs."""
    spec_json = tmp_path / "spec.test_spec.json"
    _write_spec(spec_json, ref="//specs:spec", aliases=())
    manifest = tmp_path / "manifest.txt"
    manifest.write_text(f"{spec_json}\t@spec_repo//specs:spec\n", encoding="utf-8")

    specs = load_test_spec_manifest(manifest)

    assert _goal(specs, "@spec_repo//specs:spec") == "goal"
    assert _goal(specs, "//specs:spec") == "goal"  # fallback by the repo-relative ref


def test_fallback_claimed_by_two_specs_is_ambiguous(tmp_path):
    first, second = tmp_path / "a.test_spec.json", tmp_path / "b.test_spec.json"
    _write_spec(first, aliases=())
    _write_spec(second, aliases=(), goal="other")
    manifest = tmp_path / "manifest.txt"
    manifest.write_text(f"{first}\t//pkg:spec\n{second}\t@other//pkg:spec\n", encoding="utf-8")

    specs = load_test_spec_manifest(manifest)

    assert _goal(specs, "//pkg:spec") == "goal"  # explicit reference wins over the ambiguous fallback
    assert _goal(specs, "@other//pkg:spec") == "other"


def test_fallback_without_explicit_reference_is_ambiguous(tmp_path):
    first, second = tmp_path / "a.test_spec.json", tmp_path / "b.test_spec.json"
    _write_spec(first, aliases=())
    _write_spec(second, aliases=(), goal="other")
    manifest = tmp_path / "manifest.txt"
    manifest.write_text(f"{first}\n{second}\n", encoding="utf-8")

    assert load_test_spec_manifest(manifest)["//pkg:spec"] is None


def test_no_manifest_yields_no_specs():
    assert load_test_spec_manifest(None) == {}


def test_unreadable_spec_json_raises(tmp_path):
    manifest = tmp_path / "manifest.txt"
    manifest.write_text(f"{tmp_path / 'missing.json'}\n", encoding="utf-8")
    with pytest.raises(ValueError, match="Cannot read test specification"):
        load_test_spec_manifest(manifest)


if __name__ == "__main__":
    import sys

    sys.exit(pytest.main([__file__, "-v"]))
