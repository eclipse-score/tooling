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
"""Contract between the lobster_generator activity text and lobster_rst_report."""

import io
import json

from docutils.core import publish_doctree
from lobster.common.items import Activity, Tracing_Tag
from lobster.common.location import Void_Reference
from lobster_rst_report._helpers import RstUtils

from test_case_coverage.compute_lock import LockFile, RequirementEntry, TestCase, TestSpec, TestStep
from test_case_coverage.lobster_generator import generate_lobster

_SPEC = TestSpec(
    ref="//pkg:spec",
    goal="- goal\n\n`a` *b* c_",
    focus="1. focus",
    steps=(
        TestStep(action="act ::", expected=".. exp"),
        TestStep(precondition="pre", action="a1\na2", expected="e"),
    ),
)

_TEST_CASES = (
    TestCase(uid="S:A_b", given="*ptr", when="", then="ends ::"),
    TestCase(uid="S:Spec", spec=_SPEC),
)


def _rendered(tmp_path) -> list[str]:
    out = tmp_path / "out.lobster"
    lock = LockFile(
        schema_version=3, requirements=[RequirementEntry(id="P.R", version="1", test_cases=list(_TEST_CASES))]
    )
    generate_lobster(lock, None, "//pkg:cov", out)
    data = json.loads(out.read_text())["data"][0]
    item = Activity(
        tag=Tracing_Tag("test_case_coverage", "P.R"),
        location=Void_Reference(),
        framework=data["framework"],
        kind=data["kind"],
        text=data["text"],
    )
    return RstUtils.description(item)


def test_report_renders_test_cases_and_steps(tmp_path):
    lines = _rendered(tmp_path)
    assert "**S:A\\_b**" in lines
    assert "**S:Spec**" in lines
    assert "   <hr>" in lines
    assert ".. list-table:: Test steps" in lines
    assert not [line for line in lines if line.startswith((":Test case:", ":Step "))]


def test_report_output_is_valid_rst(tmp_path):
    body = "\n".join(f"   {line}" if line else "" for line in _rendered(tmp_path))
    warnings = io.StringIO()
    publish_doctree(
        f".. pull-quote::\n\n{body}\n",
        settings_overrides={"warning_stream": warnings, "report_level": 2, "halt_level": 5},
    )
    assert warnings.getvalue() == ""


if __name__ == "__main__":
    import sys

    import pytest

    sys.exit(pytest.main([__file__, "-v"]))
