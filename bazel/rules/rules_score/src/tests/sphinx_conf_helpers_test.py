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
"""Unit tests for sphinx_conf_helpers."""

import tempfile
import unittest
from pathlib import Path

from sphinx_conf_helpers import check_graphviz_dot


class TestCheckGraphvizDot(unittest.TestCase):
    def _dot(self, script: str) -> str:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        dot = Path(tmp.name, "dot")
        dot.write_text(f"#!/bin/sh\n{script}\n", encoding="utf-8")
        dot.chmod(0o755)
        return str(dot)

    def test_accepts_a_dot_that_runs(self) -> None:
        check_graphviz_dot(self._dot("cat >/dev/null"))

    def test_fails_when_dot_does_not_lay_out(self) -> None:
        for dot in (self._dot("echo broken sysroot >&2; exit 1"), "/nonexistent/dot"):
            with self.assertRaisesRegex(RuntimeError, "does not run"):
                check_graphviz_dot(dot)


if __name__ == "__main__":
    unittest.main()
