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
"""TL1 tests of the coverage runner inputs in coverage_lock.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:coverage_lock.bzl", "coverage_env", "requirement_manifest", "test_spec_manifest")

def _file(name):
    return struct(path = "bazel-out/" + name, short_path = name)

def coverage_lock_test_suite(name):
    """Defines loading-phase tests for the coverage runner inputs.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    files = [_file("a.lobster"), _file("b.lobster")]
    loadingtest.equals(env, "requirement_manifest_path", "bazel-out/a.lobster\nbazel-out/b.lobster\n", requirement_manifest(files, "path"))
    loadingtest.equals(env, "requirement_manifest_short_path", "a.lobster\nb.lobster\n", requirement_manifest(files, "short_path"))
    loadingtest.equals(env, "requirement_manifest_empty", "\n", requirement_manifest([], "path"))

    specs = [struct(spec_json = _file("s1.json"), reference = "//p:s1"), struct(spec_json = _file("s2.json"), reference = "@r//p:s2")]
    loadingtest.equals(env, "test_spec_manifest_path", "bazel-out/s1.json\t//p:s1\nbazel-out/s2.json\t@r//p:s2\n", test_spec_manifest(specs, "path"))
    loadingtest.equals(env, "test_spec_manifest_short_path", "s1.json\t//p:s1\ns2.json\t@r//p:s2\n", test_spec_manifest(specs, "short_path"))
    loadingtest.equals(env, "test_spec_manifest_empty", "", test_spec_manifest([], "path"))

    label = Label("//pkg/sub:comp")
    manifest, gtest, spec_manifest = _file("m.txt"), _file("g.lobster"), _file("sm.txt")
    loadingtest.equals(
        env,
        "coverage_env_without_integration",
        {
            "TEST_CASE_COVERAGE_LOBSTER_MANIFEST": "m.txt",
            "TEST_CASE_COVERAGE_GTEST_LOBSTER": "g.lobster",
            "TEST_CASE_COVERAGE_SPEC_MANIFEST": "sm.txt",
            "TEST_CASE_COVERAGE_LABEL": str(label),
            "TEST_CASE_COVERAGE_PACKAGE": "//pkg/sub",
        },
        coverage_env("short_path", manifest, gtest, spec_manifest, label),
    )
    loadingtest.equals(
        env,
        "coverage_env_with_integration",
        "bazel-out/i.lobster",
        coverage_env("path", manifest, gtest, spec_manifest, label, _file("i.lobster"))["TEST_CASE_COVERAGE_INTEGRATION_TEST_LOBSTER"],
    )
    loadingtest.equals(
        env,
        "coverage_env_root_package",
        "//",
        coverage_env("path", manifest, gtest, spec_manifest, struct(package = ""))["TEST_CASE_COVERAGE_PACKAGE"],
    )
