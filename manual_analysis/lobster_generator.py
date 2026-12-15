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
"""Write the LOBSTER activity file for manual verification results."""

from __future__ import annotations

from pathlib import Path

from lobster.common.io import lobster_write
from lobster.common.items import Activity, Tracing_Tag
from lobster.common.location import File_Reference


def _lobster_tag_id(analysis_label: str) -> str:
    """Convert a canonical Bazel label to a LOBSTER ID, retaining repository identity."""
    return analysis_label.removeprefix("@@")


def write_lobster_file(
    requirements: list[str],
    analysis_passed: bool,
    results_file_path: str,
    analysis_label: str,
    output_path: Path,
) -> None:
    """Write one activity item tracing the manual analysis to its requirements.

    Args:
        requirements: List of requirement identifiers
        analysis_passed: True if the assertion passed
        results_file_path: Path to the manual analysis results file
        analysis_label: Canonical Bazel label of the manual analysis target
        output_path: Path where the .lobster file should be written
    """
    item = Activity(
        tag=Tracing_Tag("manualanalysis", _lobster_tag_id(analysis_label)),
        location=File_Reference(results_file_path),
        framework="manual_analysis",
        kind="Manual Analysis Run",
        text=f"Manual verification: {analysis_label}",
        status="ok" if analysis_passed else "fail",
    )
    for requirement in sorted(requirements):
        item.add_tracing_target(Tracing_Tag.from_text("req", requirement))

    output_path.parent.mkdir(parents=True, exist_ok=True)
    with output_path.open("w", encoding="utf-8") as output:
        lobster_write(output, Activity, "manual_analysis", [item])
