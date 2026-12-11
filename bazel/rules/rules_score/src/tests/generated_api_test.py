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

"""Regression checks for the stardoc-generated API markdown."""

import os
from pathlib import Path

from python.runfiles import runfiles


def _runfile(variable: str) -> Path:
    resolver = runfiles.Create()
    if resolver is None:
        raise RuntimeError("Bazel runfiles are unavailable")
    path = resolver.Rlocation(os.environ[variable])
    if path is None:
        raise FileNotFoundError(os.environ[variable])
    return Path(path)


def test_generated_api_documents_all_attributes() -> None:
    """Every forwarded attribute carries a description."""
    api = _runfile("RULES_SCORE_API").read_text(encoding="utf-8")
    toolchain = _runfile("SPHINX_TOOLCHAIN_API").read_text(encoding="utf-8")
    assert "_undocumented_" not in api
    assert "_undocumented_" not in toolchain
    assert "Sphinx build executable." in toolchain
    assert "Template used to generate Sphinx configuration." in toolchain


def test_generated_macro_arguments_include_types() -> None:
    """Keep generated macro parameters as useful as rule attributes."""
    for variable in ("RULES_SCORE_API", "SPHINX_TOOLCHAIN_API"):
        lines = _runfile(variable).read_text(encoding="utf-8").splitlines()
        fields = 0
        for index, line in enumerate(lines):
            if not line.startswith(":arg "):
                continue
            fields += 1
            description = lines[index + 1].strip()
            if description.startswith("{default-value}`"):
                description = lines[index + 2].strip()
            assert description.startswith("{type}`"), f"{variable}: {line}"
        assert fields


def test_generated_macro_types_are_declared() -> None:
    """Declare input types for representative macro arguments."""
    api = _runfile("RULES_SCORE_API").read_text(encoding="utf-8")
    for function, argument, expected in (
        ("assumed_system_requirements", "spec", "label | list[label]"),
        ("dependable_element", "deps", "list[label]"),
        ("sphinx_module", "renamed_srcs", "dict[label, str]"),
        ("unit", "test_specs", "list[label]"),
    ):
        section = api.split(f"{{bzl:function}} {function}(", 1)[1].split("{bzl:function} ", 1)[0]
        field = section.split(f":arg {argument}:\n", 1)[1].split("\n:arg ", 1)[0]
        assert f"{{type}}`{expected}`" in field
