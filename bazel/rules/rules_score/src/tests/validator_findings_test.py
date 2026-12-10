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

"""Tests for the generated validator findings reference."""

import os
import re
from pathlib import Path

import pytest
import validator_findings
from python.runfiles import runfiles


def _runfile_paths(variable: str) -> list[Path]:
    resolver = runfiles.Create()
    if resolver is None:
        raise RuntimeError("Bazel runfiles are unavailable")
    paths = []
    for name in os.environ[variable].split():
        path = resolver.Rlocation(name)
        if path is None:
            raise FileNotFoundError(name)
        paths.append(Path(path))
    return paths


def test_renders_named_and_unnamed_findings(tmp_path: Path) -> None:
    """Preserve triggers and distinguish named from unnamed findings."""
    spec = tmp_path / "example_validator.md"
    spec.write_text(
        "# Example\n\n## Failure Cases\n\n"
        "| Failure case | Finding |\n|---|---|\n"
        "| A `call` is missing | `MissingCall` |\n\n## Next\n",
        encoding="utf-8",
    )
    other = tmp_path / "another_validator.md"
    other.write_text(
        "## Failure Cases\n\n| Failure case | Validation rule |\n|---|---|\n| Invalid `A\\|B` | Consistency |\n",
        encoding="utf-8",
    )

    output = validator_findings.render_findings([spec, other])

    assert (
        "| `MissingCall` | {doc}`Example Validator </development/validator_specs/example_validator>` | "
        "A `call` is missing |"
    ) in output
    assert (
        "| - | {doc}`Another Validator </development/validator_specs/another_validator>` | Invalid `A\\|B` |"
    ) in output


def test_reads_tables_under_subheadings(tmp_path: Path) -> None:
    """Collect every table of the section, including those under ### headings."""
    spec = tmp_path / "grouped.md"
    spec.write_text(
        "## Failure Cases\n\n### First\n\n| Failure case | Finding |\n|---|---|\n| One | `One` |\n\n"
        "### Second\n\n| Failure case | Finding |\n|---|---|\n| Two | `Two` |\n",
        encoding="utf-8",
    )

    assert [finding.code for finding in validator_findings.read_findings(spec)] == ["One", "Two"]


def test_rejects_malformed_failure_table(tmp_path: Path) -> None:
    """Report malformed tables instead of omitting cases."""
    spec = tmp_path / "broken.md"
    spec.write_text("## Failure Cases\n\n| Failure case | Finding |\n|---|---|\n| Missing |\n", encoding="utf-8")

    with pytest.raises(ValueError, match="two non-empty table cells"):
        validator_findings.read_findings(spec)


def test_rejects_missing_failure_section(tmp_path: Path) -> None:
    """Report a specification without its expected failure table."""
    spec = tmp_path / "broken.md"
    spec.write_text("# Validator\n", encoding="utf-8")

    with pytest.raises(ValueError, match="missing Failure Cases section"):
        validator_findings.read_findings(spec)


def test_specifications_cover_emitted_finding_codes() -> None:
    """Keep the index aligned with named findings emitted by validators.

    Codes are read from `.field("finding", ...)` and `ref_error(..., "rule", "Code")`. An
    expression of another shape fails the test on purpose: extend the scan below
    rather than letting a new emission go unchecked.
    """
    documented = {
        finding.code
        for path in _runfile_paths("VALIDATOR_SPECS")
        for finding in validator_findings.read_findings(path)
        if finding.code is not None
    }
    emitted = set()
    field_pattern = re.compile(r'\.field\(\s*"finding"\s*,\s*([^,\n)]+)')
    ref_pattern = re.compile(r'\bref_error\(\s*[^,()\n]+,\s*"[^"]+",\s*"([^"]+)"\s*,?\s*\)')
    for path in _runfile_paths("VALIDATOR_SOURCES"):
        source = path.read_text(encoding="utf-8")
        refs = set(ref_pattern.findall(source))
        for raw_expression in field_pattern.findall(source):
            expression = raw_expression.strip()
            literal = re.fullmatch(r'"([A-Za-z][A-Za-z0-9_]*)"', expression)
            if literal:
                emitted.add(literal.group(1))
            elif expression == "finding" and refs:
                emitted.update(refs)
            else:
                pytest.fail(f"{path}: cannot determine finding code from {expression!r}")

    assert emitted
    assert documented == emitted, f"undocumented: {emitted - documented}; not emitted: {documented - emitted}"
