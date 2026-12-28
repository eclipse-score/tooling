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

def _output_group(name, target, group):
    native.filegroup(
        name = name,
        srcs = [target],
        output_group = group,
    )
    return ":" + name

def _model_test(name, data, env):
    rust_test(
        name = name,
        srcs = [Label("//sysmlv2/integration_test:model_test.rs")],
        data = data,
        env = env,
        deps = [
            "@crates_score_tooling//:assert-json-diff",
            "@crates_score_tooling//:serde_json",
        ],
    )

def sysmlv2_source_test(name, model, library = Label("//sysmlv2:standard_library")):
    """Checks SysML source validity with the toolkit's strict check.

    Args:
        name: Test target name.
        model: SysML model source.
        library: Prepared model library; defaults to the shared standard library.
    """
    tool = Label("//sysmlv2:sysmlv2")
    env = dict(SYSMLV2_ACTION_ENV)
    env.update({
        "LIBRARY_PATH": "$(rootpath {})".format(library),
        "MODEL_PATH": "$(rootpath {})".format(model),
        "TOOL_PATH": "$(rootpath {})".format(tool),
    })
    _model_test(name, [model, library, tool], env)

def sysmlv2_adapter_test(name, architecture, view, expected):
    """Compares one built metamodel with its golden.

    Args:
        name: Test target name.
        architecture: Prebuilt sysmlv2_architecture target.
        view: View to compare: component or class.
        expected: Metamodel JSON golden.
    """
    if view not in ["component", "class"]:
        fail("view must be component or class")
    group = "api_metamodel" if view == "class" else "component_metamodel"
    metamodel = _output_group(name + "_metamodel", architecture, group)
    data = [expected, metamodel]
    env = {
        "EXPECTED_PATH": "$(rootpath {})".format(expected),
        "METAMODEL_PATH": "$(rootpath {})".format(metamodel),
    }
    _model_test(name, data, env)
