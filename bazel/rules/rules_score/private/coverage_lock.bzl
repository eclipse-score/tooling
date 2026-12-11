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
"""Test case coverage lock check and the inputs of the coverage runner, shared by the lock check and `.update`.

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

def run_lock_check(ctx, lock_file, req_files, gtest_lobster, integration_lobster, test_specs):
    """Compares the test case coverage lock of the component of `ctx` with the computed coverage in a build action.

    The action succeeds on drift; the component test reports the findings.

    Args:
        ctx: Component rule context with `_test_runner`.
        lock_file: Committed test_case_coverage.lock.yaml File.
        req_files: Component requirement `.lobster` Files of this component.
        gtest_lobster: Unit test gtest `.lobster` File of the component.
        integration_lobster: Component test gtest `.lobster` File, or None.
        test_specs: List of struct(reference, spec_json) the test cases may reference.

    Returns:
        struct(lobster, findings): the coverage `.lobster` File and the findings File with one
        finding per line, empty when the lock is current.
    """
    prefix = ctx.label.name + "/test_case_coverage"
    req_manifest = ctx.actions.declare_file(prefix + ".manifest.txt")
    ctx.actions.write(output = req_manifest, content = requirement_manifest(req_files, "path"))
    spec_manifest = ctx.actions.declare_file(prefix + ".spec_manifest.txt")
    ctx.actions.write(output = spec_manifest, content = test_spec_manifest(test_specs, "path"))

    cov_lobster = ctx.actions.declare_file(prefix + ".lobster")
    findings = ctx.actions.declare_file(prefix + ".findings.txt")
    integration_inputs = [integration_lobster] if integration_lobster else []
    ctx.actions.run(
        executable = ctx.executable._test_runner,
        inputs = depset(
            req_files + [s.spec_json for s in test_specs] + integration_inputs +
            [gtest_lobster, req_manifest, spec_manifest, lock_file],
        ),
        outputs = [cov_lobster, findings],
        arguments = ["--findings-output", findings.path],
        env = coverage_env(
            "path",
            req_manifest,
            gtest_lobster,
            spec_manifest,
            ctx.label,
            integration_lobster,
        ) | {
            "TEST_CASE_COVERAGE_LOCK_FILE": lock_file.path,
            "TEST_CASE_COVERAGE_LOBSTER_OUTPUT": cov_lobster.path,
        },
        mnemonic = "ComponentTestCaseCoverageLockCheck",
        progress_message = "Checking test case coverage lock for {}".format(ctx.label),
    )
    return struct(lobster = cov_lobster, findings = findings)
