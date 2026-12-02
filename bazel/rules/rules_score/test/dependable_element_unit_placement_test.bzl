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
"""Analysis tests: a unit listed directly in dependable_element.components is rejected; unit scope is enforced."""

load("@bazel_skylib//lib:unittest.bzl", "analysistest", "asserts")

def _toplevel_unit_rejected_test_impl(ctx):
    env = analysistest.begin(ctx)
    asserts.expect_failure(env, "is a unit; wrap it in a component")
    return analysistest.end(env)

toplevel_unit_rejected_test = analysistest.make(
    _toplevel_unit_rejected_test_impl,
    expect_failure = True,
)

def _unit_scope_fails_test_impl(ctx):
    env = analysistest.begin(ctx)
    asserts.expect_failure(env, "bare_scope_unit depends on")
    return analysistest.end(env)

unit_scope_fails_test = analysistest.make(
    _unit_scope_fails_test_impl,
    expect_failure = True,
)
