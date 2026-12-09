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
"""Tests for lobster_generator.py (lobster activity output)."""

import json

from test_case_coverage.compute_lock import LockFile, RequirementEntry, TestCase, TestSpec, TestStep
from test_case_coverage.lobster_generator import generate_lobster

_ACT_TRACE_VERSION = 3


def _make_lock(*reqs):
    return LockFile(schema_version=3, requirements=list(reqs))


def _req(req_id, *tcs, version="1"):
    return RequirementEntry(id=req_id, version=version, test_cases=list(tcs))


def _tc(uid="Suite:A", given="g", when="w", then="t", gtest_tag=""):
    return TestCase(uid=uid, given=given, when=when, then=then, gtest_tag=gtest_tag)


def test_generates_valid_lobster_json(tmp_path):
    computed = _make_lock(_req("P.R", _tc()))
    committed = _make_lock(_req("P.R", _tc()))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    data = json.loads(out.read_text())
    assert data["schema"] == "lobster-act-trace"
    assert data["version"] == _ACT_TRACE_VERSION
    assert data["generator"] == "test_case_coverage"
    assert len(data["data"]) == 1


def test_one_activity_per_requirement(tmp_path):
    """Each requirement produces exactly one Activity, even if the same test covers both."""
    tc = _tc(uid="S:T")
    computed = _make_lock(_req("P.A", tc), _req("P.B", tc))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    data = json.loads(out.read_text())["data"]
    tags = [item["tag"] for item in data]
    assert sorted(tags) == ["test_case_coverage P.A", "test_case_coverage P.B"]


def test_covered_test_has_status_ok(tmp_path):
    computed = _make_lock(_req("P.R", _tc()))
    committed = _make_lock(_req("P.R", _tc()))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item["status"] == "ok"


def test_uncovered_test_has_drift_message(tmp_path):
    tc_new = TestCase(uid="Suite:A", given="g", when="w", then="new")
    tc_old = TestCase(uid="Suite:A", given="g", when="w", then="old")
    computed = _make_lock(_req("P.R", tc_new))
    committed = _make_lock(_req("P.R", tc_old))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item["status"] == "fail"
    assert any("test case coverage not confirmed" in m for m in item["messages"])


def test_new_test_not_in_committed_has_status_fail(tmp_path):
    computed = _make_lock(_req("P.R", _tc()))
    committed = _make_lock(_req("P.R"))  # no test cases
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item["status"] == "fail"


def test_emitted_even_with_none_committed(tmp_path):
    computed = _make_lock(_req("P.R", _tc()))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    assert out.exists()
    data = json.loads(out.read_text())
    assert data["data"][0]["status"] == "fail"


def test_tracing_ref_points_to_requirement(tmp_path):
    computed = _make_lock(_req("P.R", _tc("S.A")))
    committed = _make_lock(_req("P.R", _tc("S.A")))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert "req P.R" in item["refs"]


def test_tracing_ref_points_to_each_gtest_item(tmp_path):
    """Every test case with a gtest_tag gets a native cross-reference to its
    underlying gtest lobster item, so the rendered report can link to it.
    """
    tc_a = _tc(uid="//pkg/Suite:A", gtest_tag="Suite:A")
    tc_b = _tc(uid="//pkg/Suite:B", gtest_tag="Suite:B")
    computed = _make_lock(_req("P.R", tc_a, tc_b))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert "gtest Suite:A" in item["refs"]
    assert "gtest Suite:B" in item["refs"]


def test_no_gtest_ref_when_gtest_tag_missing(tmp_path):
    computed = _make_lock(_req("P.R", _tc(gtest_tag="")))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert not any(ref.startswith("gtest ") for ref in item["refs"])


def test_item_location_is_always_void(tmp_path):
    """The aggregate Activity has no single canonical source once it groups
    multiple test cases, so its own location always stays void; the real
    per-test source is reachable via the gtest cross-references instead.
    """
    computed = _make_lock(_req("P.R", _tc(uid="S:A", gtest_tag="S:A"), _tc(uid="S:B", gtest_tag="S:B")))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item["location"]["kind"] == "void"


def test_text_contains_gwt(tmp_path):
    computed = _make_lock(_req("P.R", _tc(given="g1", when="w1", then="t1")))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert "g1" in item.get("text", "")
    assert "w1" in item.get("text", "")
    assert "t1" in item.get("text", "")


def test_empty_gwt_omits_text(tmp_path):
    computed = _make_lock(_req("P.R", _tc(given="", when="", then="")))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item.get("text") is None


def test_text_omits_empty_when(tmp_path):
    computed = _make_lock(_req("P.R", _tc(uid="S:A_b", given="*ptr", when="", then="x_")))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    text = json.loads(out.read_text())["data"][0]["text"]
    assert text == ":Test case: S:A_b\n:Given: *ptr\n:Then: x_"


def test_requirement_with_no_test_cases_produces_no_activity(tmp_path):
    computed = _make_lock(_req("P.R"))  # no test cases
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    assert json.loads(out.read_text())["data"] == []


def test_text_contains_all_test_gwt_blocks(tmp_path):
    computed = _make_lock(
        _req(
            "P.R",
            _tc(uid="S:A", given="g1", when="w1", then="t1"),
            _tc(uid="S:B", given="g2", when="w2", then="t2"),
        )
    )
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    text = json.loads(out.read_text())["data"][0].get("text", "")
    assert "g1" in text and "g2" in text


def test_removed_test_case_causes_fail(tmp_path):
    """Committed lock has 2 tests; computed has only 1 (tracing tag removed) → PARTIAL."""
    tc_a = _tc(uid="S:A")
    tc_b = _tc(uid="S:B")
    computed = _make_lock(_req("P.R", tc_a))  # S:B disappeared
    committed = _make_lock(_req("P.R", tc_a, tc_b))  # S:B was committed
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item["status"] == "fail"
    assert any("test case coverage not confirmed" in m for m in item["messages"])


def test_version_changed_causes_fail(tmp_path):
    """Requirement version bump in computed but committed lock still has old version → fail."""
    tc = _tc()
    computed = _make_lock(_req("P.R", tc, version="2"))
    committed = _make_lock(_req("P.R", tc, version="1"))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item["status"] == "fail"
    assert any("test case coverage not confirmed" in m for m in item["messages"])
    assert any("Requirement Version updated" in m for m in item["messages"])


def test_same_version_and_gwt_is_ok(tmp_path):
    tc = _tc()
    lock = _make_lock(_req("P.R", tc, version="3"))
    out = tmp_path / "out.lobster"
    generate_lobster(lock, lock, "//pkg:cov", out)
    assert json.loads(out.read_text())["data"][0]["status"] == "ok"


def test_partial_drift_in_one_test_case_fails_whole_requirement(tmp_path):
    """Activity is ok only when every test case in the req matches committed."""
    tc_ok = _tc(uid="S:A", given="g", when="w", then="t")
    tc_drift = TestCase(uid="S:B", given="g", when="w", then="new")
    tc_old = TestCase(uid="S:B", given="g", when="w", then="old")
    computed = _make_lock(_req("P.R", tc_ok, tc_drift))
    committed = _make_lock(_req("P.R", tc_ok, tc_old))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, committed, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert item["status"] == "fail"


def test_not_covered_message_includes_label(tmp_path):
    computed = _make_lock(_req("P.R", _tc()))
    out = tmp_path / "out.lobster"
    generate_lobster(computed, None, "//pkg:cov", out)
    item = json.loads(out.read_text())["data"][0]
    assert any("//pkg:cov" in m for m in item["messages"])


# ---------------------------------------------------------------------------
# Formal test specification (test-spec)
# ---------------------------------------------------------------------------

_SPEC = TestSpec(
    ref="//pkg:spec",
    goal="line one\n\nline two",
    focus="fault injection",
    steps=(TestStep(action="act", expected="exp"), TestStep(precondition="pre", action="a1\na2", expected="e")),
)


def _spec_tc(spec=_SPEC):
    return TestCase(uid="Suite:A", spec=spec)


def test_text_contains_test_spec(tmp_path):
    out = tmp_path / "out.lobster"
    generate_lobster(_make_lock(_req("P.R", _spec_tc())), None, "//pkg:cov", out)
    text = json.loads(out.read_text())["data"][0]["text"]
    assert text.splitlines() == [
        ":Test case: Suite:A",
        ":Test specification: //pkg:spec",
        ":Test goal: line one",
        "",
        "   line two",
        ":Test focus: fault injection",
        ":Step 1 action: act",
        ":Step 1 expected: exp",
        ":Step 2 precondition: pre",
        ":Step 2 action: a1",
        "   a2",
        ":Step 2 expected: e",
    ]


def test_text_omits_empty_test_focus(tmp_path):
    out = tmp_path / "out.lobster"
    spec = TestSpec(ref="//pkg:spec", goal="g")
    generate_lobster(_make_lock(_req("P.R", _spec_tc(spec))), None, "//pkg:cov", out)
    text = json.loads(out.read_text())["data"][0]["text"]
    assert text == ":Test case: Suite:A\n:Test specification: //pkg:spec\n:Test goal: g"


def test_same_test_spec_is_ok(tmp_path):
    out = tmp_path / "out.lobster"
    lock = _make_lock(_req("P.R", _spec_tc()))
    generate_lobster(lock, _make_lock(_req("P.R", _spec_tc())), "//pkg:cov", out)
    assert json.loads(out.read_text())["data"][0]["status"] == "ok"


def test_changed_test_spec_fails(tmp_path):
    out = tmp_path / "out.lobster"
    changed = TestSpec(ref="//pkg:spec", goal="other", steps=_SPEC.steps)
    generate_lobster(_make_lock(_req("P.R", _spec_tc(changed))), _make_lock(_req("P.R", _spec_tc())), "//pkg:cov", out)
    assert json.loads(out.read_text())["data"][0]["status"] == "fail"


if __name__ == "__main__":
    import sys

    import pytest

    sys.exit(pytest.main([__file__, "-v"]))
