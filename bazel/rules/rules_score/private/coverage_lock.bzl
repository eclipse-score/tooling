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
"""Inputs of the test case coverage runner, shared by the lock check and `.update`.

`path_attr` selects the File path flavour: `"path"` for build actions, `"short_path"` for
runfiles of executables.
"""

def requirement_manifest(files, path_attr):
    """Returns the manifest content listing the requirement `.lobster` files, one path per line."""
    return "\n".join([getattr(f, path_attr) for f in files]) + "\n"

def test_spec_manifest(test_specs, path_attr):
    """Returns the manifest content of `<spec json path>\\t<reference>` lines."""
    return "".join(["{}\t{}\n".format(getattr(s.spec_json, path_attr), s.reference) for s in test_specs])

def coverage_env(path_attr, requirement_manifest_file, gtest_lobster, spec_manifest_file, label, integration_lobster = None):
    """Returns the `TEST_CASE_COVERAGE_*` environment keys common to the check and `.update`.

    Args:
        path_attr: "path" or "short_path".
        requirement_manifest_file: File written from `requirement_manifest`.
        gtest_lobster: gtest `.lobster` File of the component.
        spec_manifest_file: File written from `test_spec_manifest`.
        label: Label of the component.
        integration_lobster: Optional integration test `.lobster` File.

    Returns:
        Environment variables consumed by the coverage check and update tools.
    """
    env = {}
    if integration_lobster:
        env["TEST_CASE_COVERAGE_INTEGRATION_TEST_LOBSTER"] = getattr(integration_lobster, path_attr)
    env.update({
        "TEST_CASE_COVERAGE_LOBSTER_MANIFEST": getattr(requirement_manifest_file, path_attr),
        "TEST_CASE_COVERAGE_GTEST_LOBSTER": getattr(gtest_lobster, path_attr),
        "TEST_CASE_COVERAGE_SPEC_MANIFEST": getattr(spec_manifest_file, path_attr),
        "TEST_CASE_COVERAGE_LABEL": str(label),
        "TEST_CASE_COVERAGE_PACKAGE": "//" + label.package,
    })
    return env
