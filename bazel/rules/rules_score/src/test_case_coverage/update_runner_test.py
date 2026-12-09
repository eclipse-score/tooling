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
"""Tests for update_runner.py (lock file update entry point)."""

from pathlib import Path

import pytest

from test_case_coverage.compute_lock import deserialize
from test_case_coverage.conftest import write_gtest_lobster, write_req_lobster, write_test_spec_manifest
from test_case_coverage.update_runner import main as update_main

_SPEC = ":Given: g\n:When: w\n:Then: t"
_UID = "Suite:T"


def _setup(tmp_path: Path, req_ids, uid=_UID, trace=None):
    req_lobster = tmp_path / "reqs.lobster"
    write_req_lobster(req_lobster, req_ids)

    lm = tmp_path / "lobster_manifest.txt"
    lm.write_text(str(req_lobster) + "\n", encoding="utf-8")

    gtest = tmp_path / "gtest.lobster"
    traced_req = trace or (req_ids[0] if req_ids else "X")
    write_gtest_lobster(gtest, uid, traced_req)

    lock = tmp_path / "test_case_coverage.lock.yaml"
    return lm, gtest, lock


def test_update_writes_lock_file(tmp_path, monkeypatch):
    lm, gtest, lock = _setup(tmp_path, ["P.R"])
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOBSTER_MANIFEST", str(lm))
    monkeypatch.setenv("TEST_CASE_COVERAGE_GTEST_LOBSTER", str(gtest))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH", str(lock))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LABEL", "//pkg:cov")
    monkeypatch.setenv("TEST_CASE_COVERAGE_PACKAGE", "//pkg")
    update_main([])
    assert lock.exists()
    parsed = deserialize(lock.read_text())
    assert parsed.requirements[0].id == "P.R"
    assert parsed.requirements[0].version == "1"
    assert parsed.requirements[0].test_cases[0].uid == f"//pkg/{_UID}"


def test_update_warns_on_zero_linked_tests(tmp_path, monkeypatch, capsys):
    lm, gtest, lock = _setup(tmp_path, ["P.R", "P.NoTest"], trace="P.R")
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOBSTER_MANIFEST", str(lm))
    monkeypatch.setenv("TEST_CASE_COVERAGE_GTEST_LOBSTER", str(gtest))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH", str(lock))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LABEL", "//pkg:cov")
    monkeypatch.setenv("TEST_CASE_COVERAGE_PACKAGE", "//pkg")
    update_main([])  # must not raise
    captured = capsys.readouterr()
    assert "P.NoTest" in captured.err
    assert "WARNING" in captured.err


def test_update_exits_0_on_zero_linked_tests(tmp_path, monkeypatch):
    lm, gtest, lock = _setup(tmp_path, ["P.NoTest"], trace="NOMATCH")
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOBSTER_MANIFEST", str(lm))
    monkeypatch.setenv("TEST_CASE_COVERAGE_GTEST_LOBSTER", str(gtest))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH", str(lock))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LABEL", "//pkg:cov")
    monkeypatch.setenv("TEST_CASE_COVERAGE_PACKAGE", "//pkg")
    update_main([])  # should not raise SystemExit


def test_update_fails_on_missing_gwt_spec(tmp_path, monkeypatch):
    """Missing GWT specs are an ERROR that blocks the write, same as test_runner."""
    lm, gtest, lock = _setup(tmp_path, ["P.R"])
    write_gtest_lobster(gtest, _UID, "P.R", spec="")
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOBSTER_MANIFEST", str(lm))
    monkeypatch.setenv("TEST_CASE_COVERAGE_GTEST_LOBSTER", str(gtest))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH", str(lock))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LABEL", "//pkg:cov")
    monkeypatch.setenv("TEST_CASE_COVERAGE_PACKAGE", "//pkg")
    with pytest.raises(SystemExit) as exc_info:
        update_main([])
    assert exc_info.value.code == 1
    assert not lock.exists()


def test_update_allow_check_failures_writes_despite_missing_spec(tmp_path, monkeypatch):
    lm, gtest, lock = _setup(tmp_path, ["P.R"])
    write_gtest_lobster(gtest, _UID, "P.R", spec="")
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOBSTER_MANIFEST", str(lm))
    monkeypatch.setenv("TEST_CASE_COVERAGE_GTEST_LOBSTER", str(gtest))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH", str(lock))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LABEL", "//pkg:cov")
    monkeypatch.setenv("TEST_CASE_COVERAGE_PACKAGE", "//pkg")
    update_main(["--allow-check-failures"])  # must not raise
    assert lock.exists()


def test_update_writes_lock_for_spec_without_when(tmp_path, monkeypatch):
    lm, gtest, lock = _setup(tmp_path, ["P.R"])
    write_gtest_lobster(gtest, _UID, "P.R", spec=":Given: g\n:Then: t")
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOBSTER_MANIFEST", str(lm))
    monkeypatch.setenv("TEST_CASE_COVERAGE_GTEST_LOBSTER", str(gtest))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH", str(lock))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LABEL", "//pkg:cov")
    monkeypatch.setenv("TEST_CASE_COVERAGE_PACKAGE", "//pkg")
    update_main([])  # must not raise
    test_case = deserialize(lock.read_text()).requirements[0].test_cases[0]
    assert (test_case.given, test_case.when, test_case.then) == ("g", "", "t")


def test_update_missing_env_exits_1(monkeypatch):
    for var in (
        "TEST_CASE_COVERAGE_LOBSTER_MANIFEST",
        "TEST_CASE_COVERAGE_GTEST_LOBSTER",
        "TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH",
    ):
        monkeypatch.delenv(var, raising=False)
    with pytest.raises(SystemExit) as exc_info:
        update_main([])
    assert exc_info.value.code == 1


def _set_env(monkeypatch, lm, gtest, lock):
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOBSTER_MANIFEST", str(lm))
    monkeypatch.setenv("TEST_CASE_COVERAGE_GTEST_LOBSTER", str(gtest))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LOCK_FILE_WORKSPACE_PATH", str(lock))
    monkeypatch.setenv("TEST_CASE_COVERAGE_LABEL", "//pkg:cov")
    monkeypatch.setenv("TEST_CASE_COVERAGE_PACKAGE", "//pkg")


def test_update_writes_test_spec_instead_of_gwt(tmp_path, monkeypatch):
    lm, gtest, lock = _setup(tmp_path, ["P.R"])
    write_gtest_lobster(gtest, _UID, "P.R", spec=":Given: g\n:Then: t\n:Test-spec: //pkg:spec")
    _set_env(monkeypatch, lm, gtest, lock)
    monkeypatch.setenv("TEST_CASE_COVERAGE_SPEC_MANIFEST", str(write_test_spec_manifest(tmp_path)))
    update_main([])
    text = lock.read_text()
    assert "given:" not in text
    test_case = deserialize(text).requirements[0].test_cases[0]
    assert test_case.spec is not None
    assert test_case.spec.ref == "//pkg:spec"


def test_update_fails_on_unresolved_test_spec(tmp_path, monkeypatch, capsys):
    lm, gtest, lock = _setup(tmp_path, ["P.R"])
    write_gtest_lobster(gtest, _UID, "P.R", spec=":Test-spec: //pkg:missing")
    _set_env(monkeypatch, lm, gtest, lock)
    monkeypatch.setenv("TEST_CASE_COVERAGE_SPEC_MANIFEST", str(write_test_spec_manifest(tmp_path)))
    with pytest.raises(SystemExit):
        update_main([])
    assert not lock.exists()
    assert "does not resolve" in capsys.readouterr().err


if __name__ == "__main__":
    import sys

    sys.exit(pytest.main([__file__, "-v"]))
