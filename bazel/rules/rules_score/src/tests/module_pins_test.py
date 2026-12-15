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
"""Every module root of the repository pins the same lobster and trlc versions.

The example and test roots are separate modules that Bazel does not see from the
root workspace, so the test reads them from the source tree it was started from.
"""

import os
import re
import unittest
from pathlib import Path

_PINNED_MODULES = ("lobster", "trlc")
_SKIPPED_DIRECTORIES = {".git", "node_modules", "target"}
_BAZEL_DEP = re.compile(r'bazel_dep\(\s*name\s*=\s*"(?P<name>[^"]+)"\s*,\s*version\s*=\s*"(?P<version>[^"]+)"')

# Module roots that must be found, so that the search cannot silently shrink.
_EXPECTED_ROOTS = {
    "MODULE.bazel",
    "bazel/rules/rules_score/test/MODULE.bazel",
    "bazel/rules/rules_score/examples/seooc/MODULE.bazel",
    "bazel/rules/rules_score/examples/minimal/MODULE.bazel",
    "bazel/rules/rules_score/examples/integrator/MODULE.bazel",
    "bazel/rules/rules_score/examples/some_other_library/MODULE.bazel",
    "bazel/rules/rules_score/integration_test/failure_cases/MODULE.bazel",
}


def _repository_root() -> Path:
    for parent in Path(__file__).resolve().parents:
        module = parent / "MODULE.bazel"
        if module.is_file() and 'name = "score_tooling"' in module.read_text(encoding="utf-8"):
            return parent
    raise AssertionError(f"{__file__} is not inside the score_tooling source tree")


def _pins(root: Path) -> dict[str, dict[str, str]]:
    """Pinned version of each module in ``_PINNED_MODULES``, by module file relative to ``root``."""
    pins: dict[str, dict[str, str]] = {}
    for directory, subdirectories, files in os.walk(root):
        subdirectories[:] = [
            name for name in subdirectories if name not in _SKIPPED_DIRECTORIES and not name.startswith("bazel-")
        ]
        if "MODULE.bazel" not in files:
            continue
        path = Path(directory) / "MODULE.bazel"
        found = {
            match["name"]: match["version"]
            for match in _BAZEL_DEP.finditer(path.read_text(encoding="utf-8"))
            if match["name"] in _PINNED_MODULES
        }
        if found:
            pins[path.relative_to(root).as_posix()] = found
    return pins


class ModulePinsTest(unittest.TestCase):
    """Tests for the lobster and trlc pins of the module roots."""

    def test_all_module_roots_are_checked(self) -> None:
        """Given the source tree / When module roots are searched / Then the known roots are found."""
        self.assertLessEqual(_EXPECTED_ROOTS, set(_pins(_repository_root())))

    def test_all_module_roots_pin_the_same_versions(self) -> None:
        """Given every module root / When lobster and trlc pins are compared / Then each module has one version."""
        pins = _pins(_repository_root())
        for module in _PINNED_MODULES:
            with self.subTest(module=module):
                versions: dict[str, list[str]] = {}
                for path, found in pins.items():
                    if module in found:
                        versions.setdefault(found[module], []).append(path)
                self.assertLessEqual(len(versions), 1, f"{module} is pinned to different versions: {versions}")


if __name__ == "__main__":
    unittest.main()
