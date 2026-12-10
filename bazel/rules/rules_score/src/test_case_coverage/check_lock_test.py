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
"""Tests for check_lock.py (lock drift comparison and spec validation)."""

from test_case_coverage.check_lock import compare_lock_files, validate_specs
from test_case_coverage.compute_lock import SCHEMA_VERSION, LockFile, RequirementEntry, TestCase, TestSpec, TestStep


def _lock(*reqs):
    return LockFile(schema_version=SCHEMA_VERSION, requirements=list(reqs))


def _req(req_id, *test_cases, version="1"):
    return RequirementEntry(id=req_id, version=version, test_cases=list(test_cases))


def _tc(uid="Suite:TestName", given="g", when="w", then="t"):
    return TestCase(uid=uid, given=given, when=when, then=then)


def test_identical_locks_pass():
    lock = _lock(_req("P.R", _tc()))
    ok, diff = compare_lock_files(lock, lock)
    assert ok
    assert diff == []


def test_test_case_added_fails():
    committed = _lock(_req("P.R", _tc(uid="Suite:A")))
    computed = _lock(_req("P.R", _tc(uid="Suite:A"), _tc(uid="Suite:B")))
    ok, diff = compare_lock_files(committed, computed)
    assert not ok
    assert any("Suite:B" in line and "added" in line for line in diff)


def test_test_case_removed_fails():
    committed = _lock(_req("P.R", _tc(uid="Suite:A"), _tc(uid="Suite:B")))
    computed = _lock(_req("P.R", _tc(uid="Suite:A")))
    ok, diff = compare_lock_files(committed, computed)
    assert not ok
    assert any("Suite:B" in line and "removed" in line for line in diff)


def test_spec_changed_fails():
    tc_old = TestCase(uid="Suite:A", given="g", when="w", then="old")
    tc_new = TestCase(uid="Suite:A", given="g", when="w", then="new")
    committed = _lock(_req("P.R", tc_old))
    computed = _lock(_req("P.R", tc_new))
    ok, diff = compare_lock_files(committed, computed)
    assert not ok
    assert any("Suite:A" in line and "changed" in line for line in diff)


def test_requirement_added_fails():
    committed = _lock(_req("P.A"))
    computed = _lock(_req("P.A"), _req("P.B"))
    ok, diff = compare_lock_files(committed, computed)
    assert not ok
    assert any("P.B" in line and "added" in line for line in diff)


def test_requirement_removed_fails():
    committed = _lock(_req("P.A"), _req("P.B"))
    computed = _lock(_req("P.A"))
    ok, diff = compare_lock_files(committed, computed)
    assert not ok
    assert any("P.B" in line and "removed" in line for line in diff)


def test_version_changed_fails():
    committed = _lock(_req("P.R", _tc(), version="1"))
    computed = _lock(_req("P.R", _tc(), version="2"))
    ok, diff = compare_lock_files(committed, computed)
    assert not ok
    assert any("version changed" in line and "P.R" in line for line in diff)


def test_version_unchanged_passes():
    committed = _lock(_req("P.R", _tc(), version="3"))
    computed = _lock(_req("P.R", _tc(), version="3"))
    ok, _diff = compare_lock_files(committed, computed)
    assert ok


def test_description_change_does_not_fail():
    """Description is display-only — a change must not affect the drift verdict."""
    committed = _lock(RequirementEntry(id="P.R", version="1", description="old", test_cases=[_tc()]))
    computed = _lock(RequirementEntry(id="P.R", version="1", description="new", test_cases=[_tc()]))
    ok, _diff = compare_lock_files(committed, computed)
    assert ok


def test_empty_vs_empty_passes():
    ok, diff = compare_lock_files(_lock(), _lock())
    assert ok
    assert diff == []


# ---------------------------------------------------------------------------
# validate_specs tests
# ---------------------------------------------------------------------------


def test_validate_specs_passes_with_spec():
    lock = _lock(_req("P.R", _tc()))
    ok, issues = validate_specs(lock)
    assert ok
    assert issues == []


def test_validate_specs_fails_with_empty_spec():
    lock = _lock(_req("P.R", _tc(given="", when="", then="")))
    ok, issues = validate_specs(lock)
    assert not ok
    assert any("Suite:TestName" in line for line in issues)
    assert any("P.R" in line for line in issues)
    assert "(given, then)" in issues[0]  # when is never reported as missing


def test_validate_specs_fails_with_whitespace_only_spec():
    lock = _lock(_req("P.R", _tc(given="  ", when="  ", then="  ")))
    ok, _issues = validate_specs(lock)
    assert not ok


def test_validate_specs_passes_without_when():
    lock = _lock(_req("P.R", _tc(when="")))
    ok, issues = validate_specs(lock)
    assert ok
    assert issues == []


def test_validate_specs_fails_without_given():
    lock = _lock(_req("P.R", _tc(given="")))
    ok, issues = validate_specs(lock)
    assert not ok
    assert "(given)" in issues[0]


def test_validate_specs_fails_without_then():
    lock = _lock(_req("P.R", _tc(then="  ")))
    ok, issues = validate_specs(lock)
    assert not ok
    assert "(then)" in issues[0]


def test_validate_specs_reports_all_missing():
    lock = _lock(
        _req("P.A", _tc(uid="Suite:A", given="", when="", then="")),
        _req("P.B", _tc(uid="Suite:B", given="", when="", then="")),
    )
    ok, issues = validate_specs(lock)
    assert not ok
    expected_lines = (
        "[P.A] test missing GWT fields (given, then): Suite:A",
        "[P.B] test missing GWT fields (given, then): Suite:B",
    )
    for issue, expected in zip(issues, expected_lines, strict=True):
        assert expected in issue.splitlines()[0]


def test_validate_specs_empty_lock_passes():
    ok, issues = validate_specs(_lock())
    assert ok
    assert issues == []


# ---------------------------------------------------------------------------
# Formal test specification (test-spec)
# ---------------------------------------------------------------------------

_SPEC = TestSpec(ref="//pkg:spec", goal="goal", steps=(TestStep(action="a", expected="e"),))


def _spec_tc(spec=_SPEC, uid="Suite:TestName"):
    return TestCase(uid=uid, spec=spec)


def test_identical_spec_passes():
    ok, diff = compare_lock_files(_lock(_req("P.R", _spec_tc())), _lock(_req("P.R", _spec_tc())))
    assert ok, diff


def test_spec_step_changed_fails():
    changed = TestSpec(ref="//pkg:spec", goal="goal", steps=(TestStep(action="a", expected="other"),))
    ok, diff = compare_lock_files(_lock(_req("P.R", _spec_tc())), _lock(_req("P.R", _spec_tc(changed))))
    assert not ok
    assert len(diff) == 1
    assert "test-spec steps changed" in diff[0]


def test_switch_from_gwt_to_spec_fails():
    ok, diff = compare_lock_files(_lock(_req("P.R", _tc())), _lock(_req("P.R", _spec_tc())))
    assert not ok
    assert "from given/when/then to test-spec //pkg:spec" in diff[0]


def test_validate_specs_passes_with_test_spec():
    ok, issues = validate_specs(_lock(_req("P.R", _spec_tc())))
    assert ok, issues


def test_validate_specs_fails_with_unresolved_test_spec():
    tc = TestCase(uid="Suite:TestName", spec_ref="//pkg:missing")
    ok, issues = validate_specs(_lock(_req("P.R", tc)))
    assert not ok
    assert "'//pkg:missing' does not resolve" in issues[0]


if __name__ == "__main__":
    import sys

    import pytest

    sys.exit(pytest.main([__file__, "-v"]))
