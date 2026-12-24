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

"""Shared Rust integration test setup for SysML model cases."""

load("@rules_rust//rust:defs.bzl", "rust_test")
load("//sysmlv2:tool.bzl", "SYSMLV2_ACTION_ENV")

def sysmlv2_integration_test(name, model, expected, library = Label("//sysmlv2:standard_library"), expected_architecture = None):
    """Checks full model JSON against a golden file using the actual CLI.

    Args:
        name: Test target name.
        model: SysML model source.
        expected: Expected full model JSON with canonicalized model IDs.
        library: Prepared model library; defaults to the shared standard library.
        expected_architecture: Optional adapter metamodel golden; also runs the architecture validator.
    """
    tool = Label("//sysmlv2:sysmlv2")
    data = [model, library, expected, tool]
    env = dict(SYSMLV2_ACTION_ENV, **{
        "EXPECTED_PATH": "$(rootpath {})".format(expected),
        "LIBRARY_PATH": "$(rootpath {})".format(library),
        "MODEL_PATH": "$(rootpath {})".format(model),
        "TOOL_PATH": "$(rootpath {})".format(tool),
    })
    if expected_architecture != None:
        adapter = Label("//sysmlv2/adapter:adapter")
        validator = Label("//validation/core:validation_cli")
        data.extend([adapter, validator, expected_architecture])
        env.update({
            "ADAPTER_PATH": "$(rootpath {})".format(adapter),
            "EXPECTED_ARCHITECTURE_PATH": "$(rootpath {})".format(expected_architecture),
            "VALIDATOR_PATH": "$(rootpath {})".format(validator),
        })
    rust_test(
        name = name,
        use_libtest_harness = False,
        srcs = [Label("//sysmlv2/integration_test:model_test.rs")],
        data = data,
        env = env,
        deps = [
            "@crates_score_tooling//:assert-json-diff",
            "@crates_score_tooling//:serde_json",
        ],
    )
