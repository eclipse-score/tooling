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

load("//bazel/rules/rules_score:providers.bzl", "ComponentInfo", "ComponentTestCaseCoverageInfo")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_path")
load("//bazel/rules/rules_score/private:maturity.bzl", "tool_flag")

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

def run_lock_check(ctx, comp_target):
    """Checks the test case coverage lock of one component in a build action.

    ComponentInfo.requirements holds component requirements only; feature and assumed system
    requirements live in a separate depset. A drifted lock fails the action unless the
    maturity of the rule is development.

    Args:
        ctx: Rule context with `_test_runner`, `maturity` and a `label` to scope the outputs.
        comp_target: Component target, possibly without a lock.

    Returns:
        The coverage `.lobster` File, or None when the component declares no lock.
    """
    if ComponentTestCaseCoverageInfo not in comp_target:
        return None
    cov_info = comp_target[ComponentTestCaseCoverageInfo]
    lock_file = cov_info.test_case_coverage_lock_file
    if not lock_file:
        return None

    gtest_lobster = cov_info.gtest_lobster_file
    if not gtest_lobster:
        # A missing file means the provider contract was violated; fail clearly instead of
        # passing None to ctx.actions.run.
        fail("ComponentTestCaseCoverageInfo.gtest_lobster_file is missing for {}".format(comp_target.label))

    req_files = comp_target[ComponentInfo].requirements.to_list()

    # The label path keeps same-named components of different packages or repos apart.
    prefix = "{}/test_case_coverage/{}".format(ctx.label.name, label_path(comp_target.label))

    req_manifest = ctx.actions.declare_file(prefix + ".manifest.txt")
    ctx.actions.write(output = req_manifest, content = requirement_manifest(req_files, "path"))

    # The test_specification JSON files that test cases may reference via
    # RecordProperty("test-spec", ...), each with the label as written in the unit's test_specs.
    test_specs = cov_info.test_specs.to_list()
    spec_manifest = ctx.actions.declare_file(prefix + ".spec_manifest.txt")
    ctx.actions.write(output = spec_manifest, content = test_spec_manifest(test_specs, "path"))

    cov_lobster = ctx.actions.declare_file(prefix + ".lobster")
    integration_inputs = [cov_info.integration_test_lobster_file] if cov_info.integration_test_lobster_file else []
    ctx.actions.run(
        executable = ctx.executable._test_runner,
        inputs = depset(
            req_files + [s.spec_json for s in test_specs] + integration_inputs +
            [gtest_lobster, req_manifest, spec_manifest, lock_file],
        ),
        outputs = [cov_lobster],
        arguments = tool_flag(ctx.attr.maturity, "--allow-check-failures"),
        env = coverage_env(
            "path",
            req_manifest,
            gtest_lobster,
            spec_manifest,
            comp_target.label,
            cov_info.integration_test_lobster_file,
        ) | {
            "TEST_CASE_COVERAGE_LOCK_FILE": lock_file.path,
            "TEST_CASE_COVERAGE_LOBSTER_OUTPUT": cov_lobster.path,
        },
        mnemonic = "ComponentTestCaseCoverageLockCheck",
        progress_message = "Checking test case coverage lock for {}".format(comp_target.label),
    )
    return cov_lobster
