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

"""Integration tests for manual-analysis generation and lock validation."""

load("@lobster//:lobster.bzl", "LobsterProvider")
load("@rules_python//python:defs.bzl", "py_test")
load("@score_tooling//bazel/rules/rules_score:providers.bzl", "DependableElementLobsterInfo")
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "dependable_element")
load("@score_tooling//manual_analysis:manual_analysis.bzl", "manual_analysis")

def _manual_analysis_inputs_impl(ctx):
    analysis = ctx.actions.declare_file(ctx.label.name + ".yaml")
    results = ctx.actions.declare_file(ctx.label.name + ".json")
    lock = ctx.actions.declare_file(ctx.label.name + ".lock")
    ctx.actions.write(analysis, json.encode({
        "requirements": ["AouRootCauseAous.ConfigurationIsCorrect@1"],
        "steps": [{
            "assertion": None,
            "description": "Is the configuration correct?",
            "positive": "Yes",
            "negative": "No",
        }],
    }))
    ctx.actions.write(results, json.encode({
        "results": [{"type": "assertion", "passed": ctx.attr.passed}],
    }))
    if ctx.attr.stale_lock:
        ctx.actions.write(lock, "")
    else:
        files_manifest = ctx.actions.declare_file(ctx.label.name + "_files.tsv")
        rules_manifest = ctx.actions.declare_file(ctx.label.name + "_rules.tsv")
        ctx.actions.write(files_manifest, "\n".join([
            "{}\t{}".format(file.short_path, file.path)
            for file in [analysis, results]
        ]) + "\n")
        ctx.actions.write(rules_manifest, "\n")
        ctx.actions.run(
            executable = ctx.executable._update_lock,
            inputs = [analysis, results, files_manifest, rules_manifest],
            outputs = [lock],
            env = {
                "MANUAL_ANALYSIS_FILES_MANIFEST": files_manifest.path,
                "MANUAL_ANALYSIS_RULES_MANIFEST": rules_manifest.path,
                "MANUAL_ANALYSIS_OUTPUT": lock.path,
            },
        )
    return [OutputGroupInfo(analysis = depset([analysis]), results = depset([results]), lock = depset([lock]))]

_manual_analysis_inputs = rule(
    implementation = _manual_analysis_inputs_impl,
    attrs = {
        "passed": attr.bool(default = True),
        "stale_lock": attr.bool(default = False),
        "_update_lock": attr.label(
            default = Label("@score_tooling//manual_analysis:update_lock"),
            executable = True,
            cfg = "exec",
        ),
    },
)

def _manual_analysis_integration_config_impl(ctx):
    review = ctx.attr.review
    report = ctx.attr.index[DependableElementLobsterInfo].lobster_report
    files_by_path = {file.path: file for file in review[DefaultInfo].files.to_list()}
    evidence = files_by_path[review[LobsterProvider].lobster_input.values()[0]]
    environment = dict(review[RunEnvironmentInfo].environment)
    environment.update({
        "MANUAL_ANALYSIS_REPORT": report.short_path,
        "MANUAL_ANALYSIS_EVIDENCE": evidence.short_path,
        "MANUAL_ANALYSIS_EXPECTED_ERROR": ctx.attr.expected_error,
    })
    configuration = ctx.actions.declare_file(ctx.label.name + ".json")
    ctx.actions.write(configuration, json.encode(environment))
    runfiles = ctx.runfiles(files = [configuration, report, evidence])
    runfiles = runfiles.merge(review[DefaultInfo].default_runfiles)
    return [DefaultInfo(files = depset([configuration]), runfiles = runfiles)]

_manual_analysis_integration_config = rule(
    implementation = _manual_analysis_integration_config_impl,
    attrs = {
        "review": attr.label(providers = [LobsterProvider]),
        "index": attr.label(providers = [DependableElementLobsterInfo]),
        "expected_error": attr.string(),
    },
)

def manual_analysis_integration_test(name, passed = True, stale_lock = False, expected_error = ""):
    """Create a manual-analysis integration test.

    Args:
        name: Prefix for targets created by this macro.
        passed: Result recorded by the analysis' final assertion.
        stale_lock: Whether the lock should represent stale inputs.
        expected_error: Expected diagnostic when the test is meant to fail.
    """
    _manual_analysis_inputs(name = name + "_inputs", passed = passed, stale_lock = stale_lock, testonly = True)
    for group in ["analysis", "results", "lock"]:
        native.filegroup(name = name + "_" + group, srcs = [":" + name + "_inputs"], output_group = group, testonly = True)
    manual_analysis(
        name = name + "_review",
        contexts = [],
        analysis = ":" + name + "_analysis",
        results_file = ":" + name + "_results",
        lock_file = ":" + name + "_lock",
        tags = ["manual"],
    )
    dependable_element(
        name = name + "_element",
        architectural_design = [],
        components = [],
        dependability_analysis = [],
        integrity_level = "B",
        manual_analysis = [":" + name + "_review"],
        requirements = [],
        tests = [],
        deps = ["//:aou_derived_example_lib"],
        tags = ["manual"],
    )
    _manual_analysis_integration_config(
        name = name + "_config",
        testonly = True,
        review = ":" + name + "_review",
        index = ":" + name + "_element_index",
        expected_error = expected_error,
    )
    py_test(
        name = name,
        size = "small",
        srcs = [Label("//artifacts/manual_analysis:test_dependable_element_manual_analysis.py")],
        main = Label("//artifacts/manual_analysis:test_dependable_element_manual_analysis.py"),
        data = [":" + name + "_config"],
        env = {"MANUAL_ANALYSIS_CONFIG": "$(rootpath :{}_config)".format(name)},
        deps = ["@score_tooling//manual_analysis:manual_analysis_test_runner_lib"],
    )

def _manual_evidence_impl(ctx):
    output = ctx.actions.declare_file(ctx.label.name + ctx.attr.extension)
    ctx.actions.write(output, json.encode({
        "schema": "lobster-act-trace",
        "version": 3,
        "generator": "test",
        "data": [{
            "tag": "manualanalysis " + str(ctx.label),
            "location": {"kind": "file", "file": output.path, "line": None, "column": None},
            "name": "Manual verification: " + str(ctx.label),
            "refs": ["req " + requirement for requirement in ctx.attr.requirements],
            "just_up": [],
            "just_down": [],
            "just_global": [],
            "framework": "manual_analysis",
            "kind": "Manual Analysis Run",
            "status": "ok",
        }] if ctx.attr.requirements else [],
    }))
    unrelated = ctx.actions.declare_file(ctx.label.name + "_unrelated.lobster")
    ctx.actions.write(unrelated, "not a LOBSTER input")
    return [
        DefaultInfo(
            files = depset([unrelated] + ([] if ctx.attr.runfiles_only else [output])),
            runfiles = ctx.runfiles(files = [output]),
        ),
        LobsterProvider(lobster_input = {output.basename: output.path}),
    ]

manual_evidence = rule(
    implementation = _manual_evidence_impl,
    attrs = {
        "extension": attr.string(default = ".lobster"),
        "runfiles_only": attr.bool(default = False),
        "requirements": attr.string_list(),
    },
)

def manual_analysis_test_suite(name):
    native.test_suite(
        name = name,
        tests = [
            ":manual_analysis_integration_assertion_failure_test",
            ":manual_analysis_integration_pass_test",
            ":manual_analysis_integration_stale_lock_test",
            ":received_aou_manual_analysis_missing_test",
            ":received_aou_manual_analysis_pass_test",
            ":received_aou_component_requirements_both_pass_test",
            ":received_aou_component_requirements_only_pass_test",
        ],
    )
