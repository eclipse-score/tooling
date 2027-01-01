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
"""TL2 tests of the dependable_element analysis contract (rules_testing)."""

load("@lobster//:lobster.bzl", "LobsterProvider")
load("@rules_cc//cc:defs.bzl", "cc_library", "cc_test")
load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "ComponentRequirementsInfo",
    "DependableElementInfo",
    "FeatureRequirementsInfo",
    "ForwardedAoUInfo",
    "SphinxSourcesInfo",
)
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "assumptions_of_use",
    "component",
    "component_requirements",
    "dependability_analysis",
    "dependable_element",
    "fault_trees",
    "safety_analysis",
    "unit",
    "unit_design",
)
load(
    "//lib:analysis.bzl",
    "expect_failure_message",
    "expect_findings_severity",
    "expect_verdict_maturity_flags",
    "file_content",
    "file_write_json",
    "find_action",
    "flag_value",
    "lobster_levels",
    "lobster_sources",
    "verdict_argv",
    "verdict_steps",
)
load(
    "//lib:fixtures.bzl",
    "fixture_architectural_design",
    "fixture_asr",
    "fixture_component",
    "fixture_component_requirements",
    "fixture_dependable_element",
    "fixture_feature_requirements",
    "fixture_unit",
)

_TEST_SRC = Label("//analysis/unit:fixture_test.cc")
_TRACE_SPEC = Label("//lib:fixtures/trace/spec.lobster")
_TRACE_CASE = Label("//lib:fixtures/trace/case.lobster")
_TRACE_TESTS = Label("//lib:fixtures/trace/test_x.py")
_VERBOSITY_FLAG = str(Label("@score_tooling//bazel/rules/rules_score:verbosity"))
_VALIDATION_CLI = "validation_cli"
_TRLC_CHECK_RUNNER = "trlc_check_runner"
_LOBSTER_CI_REPORT = "lobster-ci-report"
_TRACEABILITY_REPORT = "_index_report.json"
_LOBSTER_CI_WARNING = "WARNING: lobster traceability check failed (maturity=development)"
_ASR = "Assumed System Requirements"
_FEAT = "Feature Requirements"

def _levels(env, target):
    return lobster_levels(env, target, "de_traceability_config.yaml")

def _fixture_label(target, subject_suffix, fixture_name):
    """Label of the fixture `fixture_name` created next to the subject `<prefix><subject_suffix>`."""
    prefix = target.label.name[:-len(subject_suffix)]
    return target.label.same_package_label(prefix + fixture_name)

def _validation_bundle_impl(env, target):
    bundle = file_write_json(env, target, "validation_inputs.json")
    if bundle == None:
        return
    env.expect.that_dict(bundle).keys().contains_exactly(
        ["architecture", "component_diagrams", "sequence_diagrams", "link_diagrams"],
    )
    env.expect.that_str(file_content(env, target, "structural_findings.txt")).equals("")
    architecture = find_action(env, target, "FileWrite", "architecture.json")
    if architecture == None:
        return
    env.expect.that_str(bundle["architecture"]).equals(architecture.outputs.to_list()[0].short_path)
    env.expect.that_collection(bundle["component_diagrams"]).contains_exactly([])
    env.expect.that_collection(bundle["sequence_diagrams"]).contains_exactly([])
    env.expect.that_collection(bundle["link_diagrams"]).contains_exactly([])

def _validation_bundle_test(name):
    subject = fixture_dependable_element(name + "_de")
    analysis_test(name = name, impl = _validation_bundle_impl, target = subject)

def _validation_bundle_diagrams_impl(env, targets):
    inputs_action = find_action(env, targets.index, "FileWrite", "validation_inputs.json")
    if inputs_action == None:
        return
    bundle = json.decode(inputs_action.content)
    diagrams = bundle["component_diagrams"]
    env.expect.that_collection(diagrams).has_size(1)
    if len(diagrams) != 1:
        return
    env.expect.that_str(diagrams[0]).contains("design")
    runfiles = [f.short_path for f in targets.de[DefaultInfo].default_runfiles.files.to_list()]
    env.expect.that_collection(runfiles).contains_at_least([
        diagrams[0],
        bundle["architecture"],
        inputs_action.outputs.to_list()[0].short_path,
    ])

def _validation_bundle_diagrams_test(name):
    index = fixture_dependable_element(
        name + "_de",
        designs = [fixture_architectural_design(name + "_design")],
    )
    analysis_test(
        name = name,
        impl = _validation_bundle_diagrams_impl,
        targets = {"de": ":" + name + "_de", "index": index},
    )

def _architecture_json_impl(env, target):
    architecture_json = file_write_json(env, target, "architecture.json")
    if architecture_json == None:
        return
    architecture = architecture_json["components"]
    labels = {
        key: _fixture_label(target, "_de_index", "_" + key)
        for key in ["unit_a", "unit_b", "nested", "parent"]
    }
    labels["de"] = _fixture_label(target, "_index", "")
    label = {key: str(value) for key, value in labels.items()}
    design = {key: value.name for key, value in labels.items()}

    env.expect.that_collection(architecture.keys()).contains_exactly(
        [label["de"], label["parent"], label["nested"]],
    )
    env.expect.that_dict(architecture[label["de"]]).contains_exactly({
        "design_name": design["de"],
        "components": [{"label": label["parent"], "design_name": design["parent"]}],
    })
    env.expect.that_dict(architecture[label["parent"]]).contains_exactly({
        "design_name": design["parent"],
        "components": [{"label": label["nested"], "design_name": design["nested"]}],
        "units": [{"label": label["unit_a"], "design_name": design["unit_a"]}],
    })
    env.expect.that_dict(architecture[label["nested"]]).contains_exactly({
        "design_name": design["nested"],
        "units": [{"label": label["unit_b"], "design_name": design["unit_b"]}],
    })

def _architecture_json_test(name):
    unit_a = fixture_unit(name + "_unit_a")
    unit_b = fixture_unit(name + "_unit_b")
    nested = fixture_component(name + "_nested", components = [unit_b])
    parent = fixture_component(name + "_parent", components = [nested, unit_a])
    subject = fixture_dependable_element(name + "_de", components = [parent])
    analysis_test(name = name, impl = _architecture_json_impl, target = subject)

def _validate_argv_impl(env, target):
    argv = verdict_argv(env, target, _VALIDATION_CLI)
    env.expect.that_str(flag_value(argv, "--profile")).equals("dependable-element")
    env.expect.that_str(flag_value(argv, "--log-level")).equals("warn")
    env.expect.that_str(flag_value(argv, "--inputs")).contains("validation_inputs.json")
    env.expect.that_collection(argv).contains_none_of(["--output"])

def _validate_argv_test(name):
    fixture_dependable_element(name + "_de")
    analysis_test(name = name, impl = _validate_argv_impl, target = ":" + name + "_de")

def _no_build_verdicts_impl(env, target):
    mnemonics = [action.mnemonic for action in target.actions]
    env.expect.that_collection(mnemonics).contains_none_of(["DependableElementValidate", "TrlcChecks"])

def _no_build_verdicts_test(name):
    subject = _maturity_subject(name, "release")
    analysis_test(name = name, impl = _no_build_verdicts_impl, target = subject)

def _empty_debug_output_group_impl(env, target):
    env.expect.that_collection(target[OutputGroupInfo].debug.to_list()).contains_exactly([])

def _empty_debug_output_group_test(name):
    subject = fixture_dependable_element(name + "_de")
    analysis_test(name = name, impl = _empty_debug_output_group_impl, target = subject)

def _trlc_checks_argv_impl(env, target):
    argv = verdict_argv(env, target, _TRLC_CHECK_RUNNER)
    env.expect.that_collection(argv[:5]).contains_exactly([
        "--brief",
        "--check",
        "trlc_checks.asil_coverage_check",
        "--check",
        "trlc_checks.version_pin_check",
    ]).in_order()
    others = [arg for arg in argv[5:] if not arg.endswith(".trlc")]
    env.expect.that_collection(others).has_size(1)
    env.expect.that_str(others[0]).contains("trlc/config/score_requirements_model.rsl")
    env.expect.that_collection(argv[5:]).contains_at_least(["lib/fixtures/asr.trlc"])

def _trlc_checks_argv_test(name):
    _maturity_subject(name, "release")
    analysis_test(name = name, impl = _trlc_checks_argv_impl, target = ":" + name + "_de")

def _de_verdict_argv_impl(env, target):
    argv = verdict_argv(env, target, _LOBSTER_CI_REPORT)
    env.expect.that_collection(argv).has_size(1)
    env.expect.that_str(argv[0]).contains(_TRACEABILITY_REPORT)

def _de_verdict_argv_test(name):
    _maturity_subject(name, "release")
    analysis_test(name = name, impl = _de_verdict_argv_impl, target = ":" + name + "_de")

def _non_testonly_deps_impl(env, target):
    env.expect.that_str(target[DependableElementInfo].maturity).equals("release")

# A non-testonly element can depend on a non-testonly element.
def _non_testonly_deps_test(name):
    fixture_dependable_element(name + "_dep", testonly = False)
    subject = fixture_dependable_element(name + "_de", testonly = False, deps = [":" + name + "_dep"])
    analysis_test(name = name, impl = _non_testonly_deps_impl, target = subject)

def _maturity_subject(name, maturity):
    return fixture_dependable_element(
        name + "_de",
        maturity = maturity,
        requirements = [fixture_asr(name + "_asr")],
        components = [fixture_component(name + "_component", with_coverage_lock = True)],
    )

def _maturity_targets(name, maturity):
    return {"de": ":" + name + "_de", "index": _maturity_subject(name, maturity)}

def _expect_ci_warning(env, target, maturity):
    script = file_content(env, target, target.label.name + "_verdict_test")
    env.expect.that_bool(_TRACEABILITY_REPORT in script).equals(True)
    env.expect.that_bool(_LOBSTER_CI_WARNING in script).equals(maturity == "development")

def _maturity_release_impl(env, targets):
    expect_verdict_maturity_flags(env, targets.de, "release")
    _expect_ci_warning(env, targets.de, "release")
    expect_findings_severity(env, targets.de, "release")
    env.expect.that_str(targets.de[DependableElementInfo].maturity).equals("release")

def _maturity_release_test(name):
    analysis_test(name = name, impl = _maturity_release_impl, targets = _maturity_targets(name, "release"))

def _maturity_development_impl(env, targets):
    expect_verdict_maturity_flags(env, targets.de, "development")
    _expect_ci_warning(env, targets.de, "development")
    expect_findings_severity(env, targets.de, "development")
    env.expect.that_str(targets.de[DependableElementInfo].maturity).equals("development")

def _maturity_development_test(name):
    analysis_test(name = name, impl = _maturity_development_impl, targets = _maturity_targets(name, "development"))

def _coverage_lock_verdict_runfiles_impl(env, target):
    paths = [f.short_path for f in target[DefaultInfo].default_runfiles.files.to_list()]
    env.expect.that_bool(any([path.endswith("test_case_coverage.lobster") or path.endswith("test_case_coverage.findings.txt") for path in paths])).equals(False)

def _coverage_lock_verdict_runfiles_test(name):
    fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_component", with_coverage_lock = True)],
    )
    analysis_test(name = name, impl = _coverage_lock_verdict_runfiles_impl, target = ":" + name + "_de")

def _findings(env, target):
    return [line for line in file_content(env, target, "structural_findings.txt").split("\n") if line]

def _expect_single_finding(env, target, parts):
    findings = _findings(env, target)
    env.expect.that_collection(findings).has_size(1)
    if len(findings) == 1:
        for part in parts:
            env.expect.that_str(findings[0]).contains(part)

def _integrity_findings_impl(env, target):
    _expect_single_finding(env, target, [
        "Integrity level violation",
        "(level B)",
        target.label.name.replace("_high_index", "_low") + "' (level A)",
    ])

def _integrity_findings_test(name):
    fixture_dependable_element(name + "_low", integrity_level = "A")
    subject = fixture_dependable_element(
        name + "_high",
        integrity_level = "B",
        deps = [":" + name + "_low"],
    )
    analysis_test(
        name = name,
        impl = _integrity_findings_impl,
        target = subject,
    )

def _development_unit_release_impl(env, target):
    unit_name = _fixture_label(target, "_de_index", "_unit").name
    _expect_single_finding(env, target, [
        "Unit '",
        unit_name + "' has maturity = \"development\" inside release dependable element",
    ])

def _development_unit_release_test(name):
    unit_target = fixture_unit(name + "_unit", maturity = "development")
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_component", components = [unit_target])],
    )
    analysis_test(
        name = name,
        impl = _development_unit_release_impl,
        target = subject,
    )

def _development_unit_development_impl(env, target):
    env.expect.that_collection(_findings(env, target)).contains_exactly([])

def _development_unit_development_test(name):
    unit_target = fixture_unit(name + "_unit", maturity = "development")
    subject = fixture_dependable_element(
        name + "_de",
        maturity = "development",
        components = [fixture_component(name + "_component", components = [unit_target])],
    )
    analysis_test(name = name, impl = _development_unit_development_impl, target = subject)

def _development_unit_design_release_impl(env, target):
    design_name = _fixture_label(target, "_de_index", "_unit_design").name
    _expect_single_finding(env, target, ["Unit design '", design_name + "' has maturity = \"development\" inside release"])

def _development_unit_design_release_test(name):
    unit_target = fixture_unit(name + "_unit", design_maturity = "development")
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_component", components = [unit_target])],
    )
    analysis_test(name = name, impl = _development_unit_design_release_impl, target = subject)

def _development_unit_design_development_test(name):
    unit_target = fixture_unit(name + "_unit", design_maturity = "development")
    subject = fixture_dependable_element(
        name + "_de",
        maturity = "development",
        components = [fixture_component(name + "_component", components = [unit_target])],
    )
    analysis_test(name = name, impl = _development_unit_design_development_impl, target = subject)

def _development_unit_design_development_impl(env, target):
    env.expect.that_collection(_findings(env, target)).contains_exactly([])

def _development_safety_analysis_release_impl(env, target):
    analysis_name = _fixture_label(target, "_de_index", "_sa").name
    _expect_single_finding(env, target, ["Safety analysis '", analysis_name + "' has maturity = \"development\" inside release"])

def _development_safety_analysis_release_test(name):
    subject = _element(name + "_de", dependability_analysis = [_aou_analysis(name, maturity = "development")])
    analysis_test(name = name, impl = _development_safety_analysis_release_impl, target = subject)

def _development_component_release_impl(env, target):
    component_name = _fixture_label(target, "_de_index", "_component").name
    _expect_single_finding(env, target, ["Component '", component_name + "' has maturity"])

def _development_component_release_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_component", maturity = "development")],
    )
    analysis_test(name = name, impl = _development_component_release_impl, target = subject)

def _development_dependency_release_impl(env, target):
    dependency_name = _fixture_label(target, "_de_index", "_dep").name
    _expect_single_finding(env, target, ["Dependable element '", dependency_name + "' has maturity"])

def _development_dependency_release_test(name):
    fixture_dependable_element(name + "_dep", maturity = "development")
    subject = fixture_dependable_element(name + "_de", deps = [":" + name + "_dep"])
    analysis_test(name = name, impl = _development_dependency_release_impl, target = subject)

def _integrity_findings_development_impl(env, target):
    _expect_single_finding(env, target, ["Integrity level violation", "(level B)"])

def _development_design_release_impl(env, target):
    design_name = _fixture_label(target, "_de_index", "_design").name
    _expect_single_finding(env, target, ["Architectural design '", design_name + "' has maturity"])

def _development_design_release_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        designs = [fixture_architectural_design(name + "_design", maturity = "development")],
    )
    analysis_test(
        name = name,
        impl = _development_design_release_impl,
        target = subject,
    )

def _development_design_development_impl(env, target):
    env.expect.that_collection(_findings(env, target)).contains_exactly([])

def _development_design_development_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        maturity = "development",
        designs = [fixture_architectural_design(name + "_design", maturity = "development")],
    )
    analysis_test(name = name, impl = _development_design_development_impl, target = subject)

def _integrity_findings_development_test(name):
    fixture_dependable_element(name + "_low", integrity_level = "A", maturity = "development")
    subject = fixture_dependable_element(
        name + "_high",
        integrity_level = "B",
        maturity = "development",
        deps = [":" + name + "_low"],
    )
    analysis_test(name = name, impl = _integrity_findings_development_impl, target = subject)

def _verbosity_impl(env, target):
    env.expect.that_str(flag_value(verdict_argv(env, target, _VALIDATION_CLI), "--log-level")).equals("debug")

def _verbosity_test(name):
    fixture_dependable_element(name + "_de")
    analysis_test(
        name = name,
        impl = _verbosity_impl,
        target = ":" + name + "_de",
        config_settings = {_VERBOSITY_FLAG: "debug"},
    )

def _asr_level_impl(env, target):
    levels = _levels(env, target)
    asr = levels[_ASR]
    env.expect.that_str(asr["kind"]).equals("requirements")
    env.expect.that_str(lobster_sources(asr)).contains("asr.lobster")
    env.expect.that_collection(asr.get("requires", [])).contains_exactly([[_FEAT, "Component Requirements"]])
    env.expect.that_bool("asr.lobster" in lobster_sources(levels[_FEAT])).equals(False)
    env.expect.that_collection(levels[_FEAT].get("trace-to", [])).contains(_ASR)
    env.expect.that_collection(levels["Component Requirements"].get("trace-to", [])).contains_at_least([_FEAT, _ASR])

def _asr_level_test(name):
    asr = fixture_asr(name + "_asr")
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr, feat])
    subject = fixture_dependable_element(
        name + "_de",
        requirements = [feat],
        components = [fixture_component(name + "_component", requirements = [comp_req])],
    )
    analysis_test(name = name, impl = _asr_level_impl, target = subject)

def _test_traces_impl(env, target):
    levels = _levels(env, target)
    env.expect.that_collection(levels["Test Specifications"].get("trace-to", [])).contains(_FEAT)
    env.expect.that_collection(levels["Test Cases"].get("trace-to", [])).contains("Test Specifications")
    env.expect.that_collection(levels[_FEAT].get("requires", [])).contains_exactly([
        ["Component Requirements", "Test Specifications"],
    ])

    # The report pages are generated first and enriched afterwards, so the published
    # directory is the output of the snapshot action.
    report = find_action(env, target, "SnapshotTraceability", "traceability_report")
    if report == None:
        return
    argv = report.argv
    env.expect.that_bool("--sources" in argv).equals(True)
    env.expect.that_bool(any([arg.endswith("trace/test_x.py") for arg in argv])).equals(True)
    env.expect.that_bool(any([arg.endswith("trace/spec.lobster") for arg in argv])).equals(True)
    env.expect.that_bool(any([arg.endswith("trace/case.lobster") for arg in argv])).equals(True)

def _test_traces_test(name):
    asr = fixture_asr(name + "_asr")
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr, feat])
    subject = fixture_dependable_element(
        name + "_de",
        requirements = [feat],
        components = [fixture_component(name + "_component", requirements = [comp_req])],
        test_specification_traces = [_TRACE_SPEC],
        test_case_traces = [_TRACE_CASE],
        test_sources = [_TRACE_TESTS],
    )
    analysis_test(name = name, impl = _test_traces_impl, target = subject)

def _asr_direct_impl(env, target):
    levels = _levels(env, target)
    asr = levels[_ASR]
    comp = levels["Component Requirements"]
    env.expect.that_str(lobster_sources(asr)).contains("asr.lobster")
    env.expect.that_bool("requires" in asr).equals(False)
    env.expect.that_bool(_FEAT in levels).equals(False)
    env.expect.that_collection(comp.get("trace-to", [])).contains(_ASR)
    env.expect.that_collection(comp.get("trace-to", [])).contains_none_of([_FEAT])

def _asr_direct_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    subject = fixture_dependable_element(
        name + "_de",
        requirements = [asr],
        components = [fixture_component(name + "_component", requirements = [comp_req])],
    )
    analysis_test(name = name, impl = _asr_direct_impl, target = subject)

def _integration_tests_impl(env, target):
    levels = _levels(env, target)
    child = _fixture_label(target, "_de_index", "_child").name
    integration = levels["Integration Test"]
    env.expect.that_str(lobster_sources(integration)).contains(child + ".integration_tests.lobster")
    env.expect.that_collection(integration.get("trace-to", [])).contains("Component Requirements")
    env.expect.that_collection(levels["Component Requirements"].get("requires", [])).contains_exactly(
        [["Unit Test", "Integration Test"], ["Test Case Coverage"], ["Architecture"]],
    )

# Component tests of nested components cover Component Requirements alternatively to unit tests.
def _integration_tests_test(name):
    asr = fixture_asr(name + "_asr")
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    child = fixture_component(
        name + "_child",
        requirements = [fixture_component_requirements(name + "_comp_req", deps = [asr])],
        tests = [":" + name + "_test"],
    )
    subject = fixture_dependable_element(
        name + "_de",
        requirements = [asr],
        components = [fixture_component(name + "_parent", components = [child])],
    )
    analysis_test(name = name, impl = _integration_tests_impl, target = subject)

def _integration_tests_development_impl(env, target):
    comp = _levels(env, target)["Component Requirements"]
    env.expect.that_collection(comp.get("requires", [])).contains(["Unit Test", "Integration Test"])

# Component tests are an alternative to unit tests at development maturity.
def _integration_tests_development_test(name):
    asr = fixture_asr(name + "_asr")
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    child = fixture_component(
        name + "_child",
        requirements = [fixture_component_requirements(name + "_comp_req", deps = [asr])],
        tests = [":" + name + "_test"],
    )
    subject = fixture_dependable_element(
        name + "_de",
        maturity = "development",
        requirements = [asr],
        components = [child],
    )
    analysis_test(name = name, impl = _integration_tests_development_impl, target = subject)

def _integration_test_shared_impl(env, target):
    expect_failure_message(
        env,
        target,
        "{}: test {} is listed as a test of more than one component.".format(
            target.label,
            _fixture_label(target, "_de_index", "_test"),
        ),
    )

def _integration_test_shared_test(name):
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    subject = fixture_dependable_element(
        name + "_de",
        components = [
            fixture_component(name + "_a", tests = [":" + name + "_test"]),
            fixture_component(name + "_b", tests = [":" + name + "_test"]),
        ],
    )
    analysis_test(name = name, impl = _integration_test_shared_impl, target = subject, expect_failure = True)

def _coverage_sources(env, target):
    level = _levels(env, target).get("Test Case Coverage", {})
    return [
        path.split("/")[-2]
        for path in level.get("source", [])
        if path.endswith("/test_case_coverage.lobster")
    ]

def _nested_coverage_lock_impl(env, target):
    nested = _fixture_label(target, "_de_index", "_nested")
    env.expect.that_collection(_coverage_sources(env, target)).contains_exactly([nested.name])
    env.expect.that_collection([a.mnemonic for a in target.actions]).contains_none_of(["ComponentTestCaseCoverageLockCheck"])

# The lock check of a nested component reaches the element although its parent declares none.
def _nested_coverage_lock_test(name):
    nested = fixture_component(name + "_nested", with_coverage_lock = True)
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_parent", components = [nested])],
    )
    analysis_test(name = name, impl = _nested_coverage_lock_impl, target = subject)

def _nested_and_parent_coverage_lock_impl(env, target):
    env.expect.that_collection(_coverage_sources(env, target)).contains_exactly([
        _fixture_label(target, "_de_index", "_nested").name,
        _fixture_label(target, "_de_index", "_parent").name,
    ])

def _nested_and_parent_coverage_lock_test(name):
    nested = fixture_component(name + "_nested", with_coverage_lock = True)
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_parent", components = [nested], with_coverage_lock = True)],
    )
    analysis_test(name = name, impl = _nested_and_parent_coverage_lock_impl, target = subject)

def _shared_coverage_lock_impl(env, target):
    shared = _fixture_label(target, "_de_index", "_shared")
    env.expect.that_collection(_coverage_sources(env, target)).contains_exactly([shared.name])

# A component reachable from two parents contributes its coverage once.
def _shared_coverage_lock_test(name):
    shared = fixture_component(name + "_shared", with_coverage_lock = True)
    subject = fixture_dependable_element(
        name + "_de",
        components = [
            fixture_component(name + "_a", components = [shared]),
            fixture_component(name + "_b", components = [shared]),
        ],
    )
    analysis_test(name = name, impl = _shared_coverage_lock_impl, target = subject)

def _asr_only_impl(env, target, expect_checking_level):
    levels = _levels(env, target)
    if expect_checking_level:
        env.expect.that_collection(levels.get("Component Requirements", {}).get("trace-to", [])).contains(_ASR)
    else:
        env.expect.that_bool("Component Requirements" in levels).equals(False)

def _asr_only_release_impl(env, target):
    _asr_only_impl(env, target, True)

def _asr_only_release_test(name):
    subject = fixture_dependable_element(name + "_de", requirements = [fixture_asr(name + "_asr")])
    analysis_test(name = name, impl = _asr_only_release_impl, target = subject)

def _asr_only_development_impl(env, target):
    _asr_only_impl(env, target, False)

def _asr_only_development_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        maturity = "development",
        requirements = [fixture_asr(name + "_asr")],
    )
    analysis_test(name = name, impl = _asr_only_development_impl, target = subject)

_AOU_SRC = Label("//:fixtures/aou_root_cause/aou.trlc")
_ASSESSMENTS_SRC = Label("//:fixtures/aou_root_cause/assessments.trlc")
_AOU_FORWARDING = Label("//:fixtures/aou_root_cause/forwarding.yaml")
_COMP_REQ_MEASURE_SRC = Label("//:fixtures/comp_req_measure/comp_req.trlc")

def _label_path(label):
    return "_main/{}/{}".format(label.package, label.name)

def _staged(target, section):
    """Paths of the files `target` stages below `<target>/<section>/`, relative to that directory."""
    prefix = "{}/{}/{}/".format(target.label.package, target.label.name, section)
    return sorted([
        f.short_path[len(prefix):]
        for f in target[DefaultInfo].files.to_list()
        if f.short_path.startswith(prefix)
    ])

def _expect_level(env, levels, name, kind, trace_to = [], requires = [], sources = None):
    """Expects level `name` to have exactly this policy; `sources` are basenames."""
    level = dict(levels.get(name, {}))
    actual_sources = [path.split("/")[-1] for path in level.pop("source", [])]
    expected = {"name": name, "kind": kind}
    if trace_to:
        expected["trace-to"] = trace_to
    if requires:
        expected["requires"] = requires
    env.expect.where(level = name).that_dict(level).contains_exactly(expected)
    if sources != None:
        env.expect.where(level = name).that_collection(actual_sources).contains_exactly(sources)

def _element(name, dependability_analysis, maturity = "release", **kwargs):
    """dependable_element with `dependability_analysis`; returns the `<name>_index` label."""
    util.helper_target(
        dependable_element,
        name = name,
        architectural_design = [],
        dependability_analysis = dependability_analysis,
        components = kwargs.pop("components", []),
        requirements = kwargs.pop("requirements", []),
        tests = [],
        deps = kwargs.pop("deps", []),
        integrity_level = "B",
        maturity = maturity,
        **kwargs
    )
    return ":" + name + "_index"

def _aou_analysis(name, aou_measure = True, assessments = False, maturity = "release"):
    """dependability_analysis whose safety analysis has the AoU `<name>_aous` as measure."""
    util.helper_target(assumptions_of_use, name = name + "_aous", srcs = [_AOU_SRC])
    util.helper_target(fault_trees, name = name + "_fault_trees")
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        fault_trees = ":" + name + "_fault_trees",
        safety_measures = [":" + name + "_aous"] if aou_measure else [],
        assessments = [_ASSESSMENTS_SRC] if assessments else [],
        maturity = maturity,
    )
    util.helper_target(dependability_analysis, name = name + "_da", safety_analysis = [":" + name + "_sa"])
    return ":" + name + "_da"

def _aou_element(name):
    """Dependable element owning the AoU `<name>_aous`; returns the dependable_element label."""
    _element(name, dependability_analysis = [_aou_analysis(name)])
    return ":" + name

def _expect_own_aou(env, target, aou_name):
    aou = _fixture_label(target, "_de_index", aou_name)
    env.expect.that_collection(
        [f.basename for f in target[ForwardedAoUInfo].own_aou_lobster.to_list()],
    ).contains_exactly([aou.name + ".lobster"])
    env.expect.that_collection(_staged(target, "assumptions_of_use")).contains_exactly([
        _label_path(aou) + "/" + aou.name + ".rst",
        _label_path(aou) + "/" + aou.name + ".rst.inc",
    ])

def _aou_derived_impl(env, target):
    _expect_own_aou(env, target, "_aous")

def _aou_derived_test(name):
    subject = _element(name + "_de", dependability_analysis = [_aou_analysis(name)])
    analysis_test(name = name, impl = _aou_derived_impl, target = subject)

def _aou_deduplicated_impl(env, target):
    _expect_own_aou(env, target, "_aous")

def _aou_deduplicated_test(name):
    da = _aou_analysis(name)
    util.helper_target(
        safety_analysis,
        name = name + "_sa_dup",
        fault_trees = ":" + name + "_fault_trees",
        safety_measures = [":" + name + "_aous"],
    )
    util.helper_target(dependability_analysis, name = name + "_da_dup", safety_analysis = [":" + name + "_sa_dup"])
    subject = _element(name + "_de", dependability_analysis = [da, ":" + name + "_da_dup"])
    analysis_test(name = name, impl = _aou_deduplicated_impl, target = subject)

def _aou_none_impl(env, target):
    env.expect.that_collection(target[ForwardedAoUInfo].own_aou_lobster.to_list()).contains_exactly([])
    env.expect.that_collection(_staged(target, "assumptions_of_use")).contains_exactly([])

def _aou_none_test(name):
    subject = _element(name + "_de", dependability_analysis = [_aou_analysis(name, aou_measure = False)])
    analysis_test(name = name, impl = _aou_none_impl, target = subject)

def _aou_merged_impl(env, target):
    action = find_action(env, target, "MergeLobsterItems", "received_aous.lobster")
    if action == None:
        return
    aou = _fixture_label(target, "_top_index", "_lib_aous")
    env.expect.that_collection(
        [f.basename for f in action.inputs.to_list() if f.extension == "lobster"],
    ).contains_exactly([aou.name + ".lobster", "chain_forwarded_aous.lobster"])

def _aou_merged_test(name):
    lib = _aou_element(name + "_lib")
    fixture_dependable_element(name + "_mid", deps = [lib], aou_forwarding = _AOU_FORWARDING)
    subject = fixture_dependable_element(name + "_top", deps = [lib, ":" + name + "_mid"])
    analysis_test(name = name, impl = _aou_merged_impl, target = subject)

def _aou_forwarding_action_impl(env, target):
    action = find_action(env, target, "AoUForwarding", "chain_forwarded_aous.lobster")
    if action == None:
        return
    argv = action.argv
    prefix = "{}/{}/".format(target.label.package, target.label.name)
    env.expect.that_str(flag_value(argv, "--yaml")).contains("aou_root_cause/forwarding.yaml")
    env.expect.that_str(flag_value(argv, "--output")).contains(prefix + "chain_forwarded_aous.lobster")
    env.expect.that_str(flag_value(argv, "--markers-output")).contains(prefix + "forwarded_aou_markers.lobster")
    received = argv[argv.index("--input-lobster") + 1:]
    env.expect.that_collection(received).has_size(1)
    env.expect.that_str(received[0]).contains(_fixture_label(target, "_mid_index", "_lib_aous").name + ".lobster")
    env.expect.that_collection([f.basename for f in action.outputs.to_list()]).contains_exactly(
        ["chain_forwarded_aous.lobster", "forwarded_aou_markers.lobster"],
    )
    env.expect.that_collection(
        [f.basename for f in target[ForwardedAoUInfo].chain_forwarded_lobster.to_list()],
    ).contains_exactly(["chain_forwarded_aous.lobster"])
    markers = _levels(env, target)["Forwarded AoUs"]
    env.expect.that_str(lobster_sources(markers)).contains("forwarded_aou_markers.lobster")

# The forwarding tool receives the YAML and the received AoUs, and its markers feed the traceability report.
def _aou_forwarding_action_test(name):
    lib = _aou_element(name + "_lib")
    subject = fixture_dependable_element(name + "_mid", deps = [lib], aou_forwarding = _AOU_FORWARDING)
    analysis_test(name = name, impl = _aou_forwarding_action_impl, target = subject)

def _no_forwarding_action_impl(env, target):
    mnemonics = [action.mnemonic for action in target.actions]
    env.expect.that_collection(mnemonics).contains_none_of(["AoUForwarding"])
    env.expect.that_collection(target[ForwardedAoUInfo].chain_forwarded_lobster.to_list()).contains_exactly([])

# Without an aou_forwarding file no forwarding action runs.
def _no_forwarding_action_test(name):
    lib = _aou_element(name + "_lib")
    subject = fixture_dependable_element(name + "_mid", deps = [lib])
    analysis_test(name = name, impl = _no_forwarding_action_impl, target = subject)

def _empty_element_verdict_impl(env, target):
    steps = verdict_steps(env, target)
    env.expect.that_collection(steps.keys()).contains_exactly([_VALIDATION_CLI])

# An element without any requirement, component or analysis has no report, TRLC or traceability step.
def _empty_element_verdict_test(name):
    fixture_dependable_element(name + "_de")
    analysis_test(name = name, impl = _empty_element_verdict_impl, target = ":" + name + "_de")

def _diagram_inputs_impl(env, targets):
    bundle = file_write_json(env, targets.index, "validation_inputs.json")
    links = file_write_json(env, targets.index, "diagram_links_inputs.json")
    if bundle == None or links == None:
        return
    architecture = find_action(env, targets.index, "FileWrite", "architecture.json").outputs.to_list()[0]
    env.expect.that_collection(bundle["component_diagrams"]).has_size(1)
    env.expect.that_collection(bundle["sequence_diagrams"]).has_size(1)
    env.expect.that_collection(bundle["link_diagrams"]).contains_exactly([])
    env.expect.that_str(links["architecture"]).equals(architecture.path)
    env.expect.that_collection(links["component_diagrams"]).has_size(1)
    env.expect.that_collection(links["sequence_diagrams"]).has_size(1)

    # public_api and internal_api of the design, static and dynamic of the unit design.
    env.expect.that_collection(links["link_diagrams"]).has_size(4)

    action = find_action(env, targets.index, "DiagramLinks")
    if action == None:
        return
    env.expect.that_collection(action.argv[1:]).contains_at_least([
        "--profile",
        "dependable-element",
        "--links-only",
    ])
    env.expect.that_collection([f.path for f in action.inputs.to_list()]).contains_at_least(
        [architecture.path] + links["component_diagrams"] + links["sequence_diagrams"] + links["link_diagrams"],
    )

# The bundle lists static and dynamic diagrams; the links run also receives the API and unit design diagrams.
def _diagram_inputs_test(name):
    util.helper_target(
        architectural_design,
        name = name + "_design",
        package = "package_pub_api",
        static = [Label("//lib:fixtures/design.puml")],
        dynamic = ["includes/main.puml"],
        public_api = [Label("//:fixtures/clickable_example/public_api_detail.puml")],
        internal_api = [Label("//:fixtures/clickable_example/public_api_overview.puml")],
    )
    util.helper_target(
        unit_design,
        name = name + "_unit_design",
        static = [Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")],
        dynamic = ["includes/main.puml"],
    )
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [":" + name + "_unit_design"],
        implementation = [],
        tests = [],
    )
    index = fixture_dependable_element(
        name + "_de",
        designs = [":" + name + "_design"],
        components = [fixture_component(name + "_component", components = [":" + name + "_unit"])],
    )
    analysis_test(name = name, impl = _diagram_inputs_impl, targets = {"index": index})

def _assessment_config_own_aou_impl(env, target):
    levels = _levels(env, target)
    _expect_level(
        env,
        levels,
        "Root Cause Assessments",
        "requirements",
        trace_to = ["Root Causes", "Assumptions of Use"],
        sources = [_fixture_label(target, "_de_index", "_sa").name + ".lobster"],
    )
    _expect_level(
        env,
        levels,
        "Assumptions of Use",
        "requirements",
        sources = [_fixture_label(target, "_de_index", "_aous").name + ".lobster"],
    )
    _expect_level(env, levels, "Root Causes", "activity", trace_to = ["Failure Modes"])
    _expect_level(env, levels, "Component Requirements", "requirements", trace_to = [_ASR])

def _assessment_config_own_aou_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    subject = _element(
        name + "_de",
        dependability_analysis = [_aou_analysis(name, assessments = True)],
        requirements = [asr],
        components = [fixture_component(name + "_component", requirements = [comp_req])],
    )
    analysis_test(name = name, impl = _assessment_config_own_aou_impl, target = subject)

def _assessment_config_no_aou_impl(env, target):
    levels = _levels(env, target)
    _expect_level(env, levels, "Root Cause Assessments", "requirements", trace_to = ["Root Causes"], sources = [])
    env.expect.that_bool("Assumptions of Use" in levels).equals(False)
    _expect_level(env, levels, "Root Causes", "activity", trace_to = ["Failure Modes"])

def _assessment_config_no_aou_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    subject = _element(
        name + "_de",
        dependability_analysis = [_aou_analysis(name, aou_measure = False)],
        requirements = [asr],
        components = [fixture_component(name + "_component", requirements = [comp_req])],
    )
    analysis_test(name = name, impl = _assessment_config_no_aou_impl, target = subject)

def _includes_staged_impl(env, target):
    design = _label_path(_fixture_label(target, "_de_index", "_design")) + "/dynamic/"
    env.expect.that_collection(_staged(target, "architectural_design")).contains_exactly([
        design + "includes/frags/a.iuml",
        design + "includes/frags/b.iuml",
        design + "includes/index.rst",
        design + "includes/main.puml",
        design + "includes/main.puml.score.svg",
        design + "includes/main.rst",
        design + "index.rst",
    ])

def _includes_staged_test(name):
    util.helper_target(
        architectural_design,
        name = name + "_design",
        dynamic = ["includes/main.puml", "includes/frags/a.iuml", "includes/frags/b.iuml"],
    )
    subject = fixture_dependable_element(name + "_de", designs = [":" + name + "_design"])
    analysis_test(name = name, impl = _includes_staged_impl, target = subject)

def _fake_docs_impl(ctx):
    filesets = []
    for index, src in enumerate(ctx.files.srcs):
        output = ctx.actions.declare_file("{}/{}/{}".format(ctx.label.name, index, src.basename))
        ctx.actions.symlink(output = output, target_file = src)
        filesets.append(struct(files = (output,), prefix = ctx.attr.dests[index], strip_prefix = output.short_path))
    providers = [SphinxSourcesInfo(
        entries = [],
        files = depset(filesets),
        srcs = depset(),
        deps = depset(),
        aux_srcs = depset(),
    )]
    if ctx.attr.requirements_kind == "component":
        providers.append(ComponentRequirementsInfo(srcs = depset(), name = ctx.label.name))
    elif ctx.attr.requirements_kind == "feature":
        providers.append(FeatureRequirementsInfo(srcs = depset(), assumed_system_srcs = depset(), name = ctx.label.name))
    return providers

# Places `srcs[i]` at the doc tree path `dests[i]`.
_fake_docs = rule(
    implementation = _fake_docs_impl,
    attrs = {
        "srcs": attr.label_list(allow_files = True),
        "dests": attr.string_list(),
        "requirements_kind": attr.string(),
    },
)

def _fake(name, dests, requirements_kind = ""):
    util.helper_target(
        _fake_docs,
        name = name,
        srcs = ["staged_twice/content.rst", "docs_dfa.rst"][:len(dests)],
        dests = dests,
        requirements_kind = requirements_kind,
    )
    return ":" + name

def _expect_collision(env, target, message):
    expect_failure_message(env, target, "{}: {}".format(target.label, message))

def _two_labels_one_path_impl(env, target):
    _expect_collision(env, target, "'shared/a.rst' would be staged by both {} and {}; rename one of the conflicting files".format(
        _fixture_label(target, "_de_index", "_first"),
        _fixture_label(target, "_de_index", "_second"),
    ))

def _two_labels_one_path_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        checklists = [_fake(name + "_first", ["shared/a.rst"]), _fake(name + "_second", ["shared/a.rst"])],
    )
    analysis_test(name = name, impl = _two_labels_one_path_impl, target = subject, expect_failure = True)

def _one_label_one_path_impl(env, target):
    _expect_collision(env, target, "'shared/a.rst' would be staged twice from {}; two of its files resolve to the same relative path -- rename one".format(
        _fixture_label(target, "_de_index", "_first"),
    ))

def _one_label_one_path_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        checklists = [_fake(name + "_first", ["shared/a.rst", "shared/a.rst"])],
    )
    analysis_test(name = name, impl = _one_label_one_path_impl, target = subject, expect_failure = True)

def _rst_and_md_impl(env, target):
    _expect_collision(env, target, "'shared/a.rst' ({}) and 'shared/a.md' ({}) are the same page; rename one of the conflicting files".format(
        _fixture_label(target, "_de_index", "_first"),
        _fixture_label(target, "_de_index", "_second"),
    ))

def _rst_and_md_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        checklists = [_fake(name + "_first", ["shared/a.rst"]), _fake(name + "_second", ["shared/a.md"])],
    )
    analysis_test(name = name, impl = _rst_and_md_impl, target = subject, expect_failure = True)

def _component_requirements_collision_impl(env, target):
    _expect_collision(env, target, "'shared/a.rst' would be staged by both {} and {}; rename one of the conflicting files".format(
        _fixture_label(target, "_de_index", "_comp_req"),
        _fixture_label(target, "_de_index", "_feat"),
    ))

def _component_requirements_collision_test(name):
    component_requirement = _fake(name + "_comp_req", ["shared/a.rst"], requirements_kind = "component")
    subject = fixture_dependable_element(
        name + "_de",
        requirements = [_fake(name + "_feat", ["shared/a.rst"], requirements_kind = "feature")],
        components = [fixture_component(name + "_component", requirements = [component_requirement])],
    )
    analysis_test(name = name, impl = _component_requirements_collision_impl, target = subject, expect_failure = True)

def _legacy_docs_impl(ctx):
    files = depset([ctx.file.src])
    return [
        DefaultInfo(files = files),
        SphinxSourcesInfo(srcs = files, deps = depset([ctx.file.src, ctx.file.child]), aux_srcs = files),
    ]

# A SphinxSourcesInfo without `entries` and `files`: one file as doc and aux source, and a
# child page that is only in `deps`.
_legacy_docs = rule(
    implementation = _legacy_docs_impl,
    attrs = {
        "child": attr.label(allow_single_file = True),
        "src": attr.label(allow_single_file = True),
    },
)

def _legacy_provider_impl(env, target):
    checklist = _fixture_label(target, "_de_index", "_checklist")
    env.expect.that_collection(_staged(target, "checklists")).contains_exactly([
        _label_path(checklist) + "/child.rst",
        _label_path(checklist) + "/content.rst",
    ])

    # Only the pages in `srcs` are listed.
    index = file_content(env, target, "checklists.rst")
    env.expect.that_str(index).contains("checklists/{}/content".format(_label_path(checklist)))
    env.expect.that_bool("/child" in index).equals(False)

def _legacy_provider_test(name):
    util.helper_target(_legacy_docs, name = name + "_checklist", src = "staged_twice/content.rst", child = "staged_twice/child.rst")
    subject = fixture_dependable_element(name + "_de", checklists = [":" + name + "_checklist"])
    analysis_test(name = name, impl = _legacy_provider_impl, target = subject)

_SAME_NAME_A = "//analysis/dependable_element/same_name/pkg_a"
_SAME_NAME_B = "//analysis/dependable_element/same_name/pkg_b"

def _same_name_labels_impl(env, target):
    # The checklist targets are `glossary` rules, which place their files.
    env.expect.that_collection(_staged(target, "glossary")).contains_exactly([
        "_main/analysis/dependable_element/same_name/pkg_a/dup/content.rst",
        "_main/analysis/dependable_element/same_name/pkg_b/dup/content.rst",
    ])

def _same_name_labels_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        checklists = [_SAME_NAME_A + ":dup", _SAME_NAME_B + ":dup"],
    )
    analysis_test(name = name, impl = _same_name_labels_impl, target = subject)

def _same_name_units_impl(env, target):
    env.expect.that_collection(_staged(target, "units")).contains_exactly([
        "_main/analysis/dependable_element/same_name/pkg_a/dup_unit/index.rst",
        "_main/analysis/dependable_element/same_name/pkg_b/dup_unit/index.rst",
    ])

def _same_name_components_impl(env, target):
    env.expect.that_collection(_staged(target, "components")).contains_exactly([
        "_main/analysis/dependable_element/same_name/{}/dup_comp/{}.rst".format(package, page)
        for package in ["pkg_a", "pkg_b"]
        for page in ["index", "units"]
    ])
    _same_name_units_impl(env, target)

def _same_name_components_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        components = [_SAME_NAME_A + ":dup_comp", _SAME_NAME_B + ":dup_comp"],
    )
    analysis_test(name = name, impl = _same_name_components_impl, target = subject)

def _same_design_names_impl(env, target):
    units = [_label_path(_fixture_label(target, "_de_index", suffix)) for suffix in ["_unit_a", "_unit_b"]]
    env.expect.that_collection(_staged(target, "units")).contains_exactly([
        unit + "/" + f
        for unit in units
        for f in ["class_diagram.puml", "class_diagram.puml.score.svg", "design.rst.inc", "index.rst"]
    ])

def _same_design_names_test(name):
    units = []
    for x in ["a", "b"]:
        util.helper_target(
            unit_design,
            name = "{}_unit_{}_design".format(name, x),
            static = [
                Label("//lib:fixtures/unit_same_puml/unit_{}/class_diagram.puml".format(x)),
                Label("//lib:fixtures/unit_same_puml/unit_{}/design.rst".format(x)),
            ],
        )
        util.helper_target(
            unit,
            name = "{}_unit_{}".format(name, x),
            unit_design = [":{}_unit_{}_design".format(name, x)],
            implementation = [],
            tests = [],
        )
        units.append(":{}_unit_{}".format(name, x))
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_component", components = units)],
    )
    analysis_test(name = name, impl = _same_design_names_impl, target = subject)

def _toplevel_unit_rejected_impl(env, target):
    unit_label = _fixture_label(target, "_de_index", "_unit")
    element_label = _fixture_label(target, "_index", "")
    expect_failure_message(
        env,
        target,
        "dependable_element {}: {} is a unit; wrap it in a component".format(element_label, unit_label),
    )

def _toplevel_unit_rejected_test(name):
    subject = fixture_dependable_element(name + "_de", components = [fixture_unit(name + "_unit")])
    analysis_test(name = name, impl = _toplevel_unit_rejected_impl, target = subject, expect_failure = True)

def _hierarchy_cap_impl(env, target):
    expect_failure_message(env, target, "component hierarchy exceeds 1000 components")

def _hierarchy_cap_test(name):
    leaves = [fixture_component("{}_leaf_{}".format(name, i)) for i in range(1001)]
    root = fixture_component(name + "_root", components = leaves)
    subject = fixture_dependable_element(name + "_de", components = [root])
    analysis_test(name = name, impl = _hierarchy_cap_impl, target = subject, expect_failure = True)

def _scope_subject(name, maturity):
    util.helper_target(cc_library, name = name + "_dep")
    util.helper_target(cc_library, name = name + "_impl", deps = [":" + name + "_dep"])
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [],
        implementation = [":" + name + "_impl"],
        tests = [],
    )
    return fixture_dependable_element(
        name + "_de",
        maturity = maturity,
        components = [fixture_component(name + "_component", components = [":" + name + "_unit"])],
    )

def _unit_scope_release_impl(env, target):
    unit_name = _fixture_label(target, "_de_index", "_unit").name
    dep_name = _fixture_label(target, "_de_index", "_dep").name
    _expect_single_finding(env, target, [
        "Unit ",
        unit_name + " depends on ",
        dep_name + ", but the dependency is not in any certified scope",
    ])

def _unit_scope_release_test(name):
    analysis_test(
        name = name,
        impl = _unit_scope_release_impl,
        target = _scope_subject(name, "release"),
    )

def _unit_scope_development_impl(env, target):
    unit_name = _fixture_label(target, "_de_index", "_unit").name
    _expect_single_finding(env, target, [unit_name + " depends on ", "is not in any certified scope"])

def _unit_scope_development_test(name):
    analysis_test(
        name = name,
        impl = _unit_scope_development_impl,
        target = _scope_subject(name, "development"),
    )

def _manual_evidence_impl(ctx):
    output = ctx.actions.declare_file(ctx.label.name + ctx.attr.extension)
    ctx.actions.write(output, "")
    unrelated = ctx.actions.declare_file(ctx.label.name + "_unrelated.lobster")
    ctx.actions.write(unrelated, "")
    return [
        DefaultInfo(
            files = depset([unrelated] + ([] if ctx.attr.runfiles_only else [output])),
            runfiles = ctx.runfiles(files = [output]),
        ),
        LobsterProvider(lobster_input = {output.basename: output.path}),
    ]

# Manual analysis evidence: exports `<name><extension>` as LOBSTER input next to an unrelated file.
_manual_evidence = rule(
    implementation = _manual_evidence_impl,
    attrs = {
        "extension": attr.string(default = ".lobster"),
        "runfiles_only": attr.bool(default = False),
    },
)

def _evidence(name, **kwargs):
    util.helper_target(_manual_evidence, name = name, **kwargs)
    return ":" + name

def _expect_manual_analysis(env, levels, trace_to = [], sources = None):
    _expect_level(env, levels, "Manual Analysis", "activity", trace_to = trace_to, sources = sources)

def _manual_analysis_subject(name, maturity, manual_analysis, deps = []):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    return fixture_dependable_element(
        name + "_de",
        maturity = maturity,
        requirements = [asr],
        components = [fixture_component(name + "_component", requirements = [comp_req])],
        manual_analysis = manual_analysis,
        deps = deps,
    )

def _expect_report_inputs(env, target, evidence):
    report = find_action(env, target, "Action", target.label.name + "_report.json")
    if report == None:
        return
    lobster_inputs = [f.basename for f in report.inputs.to_list() if f.extension in ["lobster", "json"]]
    env.expect.that_collection(lobster_inputs).contains_at_least(evidence)
    env.expect.that_collection([b for b in lobster_inputs if b.endswith("_unrelated.lobster")]).contains_exactly([])

def _manual_analysis_development_impl(env, target):
    evidence = _fixture_label(target, "_de_index", "_evidence").name + ".lobster"
    levels = _levels(env, target)
    _expect_manual_analysis(env, levels, sources = [evidence])
    env.expect.that_bool("Received AoUs" in levels).equals(False)
    _expect_level(env, levels, "Component Requirements", "requirements", trace_to = [_ASR])
    _expect_report_inputs(env, target, [evidence])

def _manual_analysis_development_test(name):
    subject = _manual_analysis_subject(name, "development", [_evidence(name + "_evidence")])
    analysis_test(name = name, impl = _manual_analysis_development_impl, target = subject)

def _manual_analysis_release_impl(env, target):
    evidence = [
        _fixture_label(target, "_de_index", "_evidence").name + ".lobster",
        _fixture_label(target, "_de_index", "_evidence_json").name + ".json",
    ]
    levels = _levels(env, target)
    _expect_manual_analysis(env, levels, trace_to = ["Received AoUs"], sources = evidence)
    _expect_level(
        env,
        levels,
        "Received AoUs",
        "requirements",
        requires = [["Component Requirements", "Manual Analysis", "Forwarded AoUs"]],
    )
    _expect_level(env, levels, "Component Requirements", "requirements", trace_to = [_ASR, "Received AoUs"])
    _expect_report_inputs(env, target, evidence)

def _manual_analysis_release_test(name):
    subject = _manual_analysis_subject(
        name,
        "release",
        [_evidence(name + "_evidence"), _evidence(name + "_evidence_json", extension = ".json")],
        deps = [_aou_element(name + "_lib")],
    )
    analysis_test(name = name, impl = _manual_analysis_release_impl, target = subject)

def _manual_analysis_disabled_impl(env, target):
    levels = _levels(env, target)
    env.expect.that_bool("Manual Analysis" in levels).equals(False)
    _expect_level(env, levels, "Component Requirements", "requirements", trace_to = [_ASR])

def _manual_analysis_disabled_test(name):
    subject = _manual_analysis_subject(name, "development", [])
    analysis_test(name = name, impl = _manual_analysis_disabled_impl, target = subject)

def _manual_analysis_feature_layer_impl(env, target):
    levels = _levels(env, target)
    _expect_manual_analysis(env, levels)
    _expect_level(env, levels, _FEAT, "requirements", trace_to = [_ASR])
    comp = levels["Component Requirements"]
    env.expect.that_collection(comp.get("trace-to", [])).contains(_FEAT)
    env.expect.that_bool("requires" in comp).equals(False)

def _manual_analysis_feature_layer_test(name):
    asr = fixture_asr(name + "_asr")
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr, feat])
    subject = fixture_dependable_element(
        name + "_de",
        maturity = "development",
        requirements = [feat],
        components = [fixture_component(name + "_component", requirements = [comp_req])],
        manual_analysis = [_evidence(name + "_evidence")],
    )
    analysis_test(name = name, impl = _manual_analysis_feature_layer_impl, target = subject)

def _manual_analysis_missing_output_impl(env, target):
    evidence = _fixture_label(target, "_de_index", "_evidence")
    expect_failure_message(
        env,
        target,
        "manual_analysis target {} must export LOBSTER input '".format(evidence),
    )
    expect_failure_message(
        env,
        target,
        "/{}/{}.json' in DefaultInfo.files".format(evidence.package, evidence.name),
    )

def _manual_analysis_missing_output_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        manual_analysis = [_evidence(name + "_evidence", extension = ".json", runfiles_only = True)],
    )
    analysis_test(name = name, impl = _manual_analysis_missing_output_impl, target = subject, expect_failure = True)

def _received_aou_manual_analysis_impl(env, target, requires):
    levels = _levels(env, target)
    _expect_manual_analysis(env, levels, trace_to = ["Received AoUs"])
    _expect_level(
        env,
        levels,
        "Received AoUs",
        "requirements",
        requires = [requires],
        sources = [_fixture_label(target, "_de_index", "_lib_aous").name + ".lobster"],
    )
    env.expect.that_bool("Component Requirements" in levels).equals(False)

def _received_aou_manual_analysis_release_impl(env, target):
    _received_aou_manual_analysis_impl(env, target, ["Manual Analysis", "Forwarded AoUs"])

def _received_aou_manual_analysis_release_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        manual_analysis = [_evidence(name + "_evidence")],
        deps = [_aou_element(name + "_lib")],
    )
    analysis_test(name = name, impl = _received_aou_manual_analysis_release_impl, target = subject)

def _received_aou_manual_analysis_development_impl(env, target):
    _received_aou_manual_analysis_impl(env, target, ["Manual Analysis"])

def _received_aou_manual_analysis_development_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        maturity = "development",
        manual_analysis = [_evidence(name + "_evidence")],
        deps = [_aou_element(name + "_lib")],
    )
    analysis_test(name = name, impl = _received_aou_manual_analysis_development_impl, target = subject)

def _received_aou_component_requirements_impl(env, target, with_manual_analysis):
    levels = _levels(env, target)
    _expect_level(env, levels, "Component Requirements", "requirements", trace_to = ["Received AoUs"])
    if with_manual_analysis:
        _expect_manual_analysis(env, levels, trace_to = ["Received AoUs"])
    else:
        env.expect.that_bool("Manual Analysis" in levels).equals(False)
    handlers = ["Component Requirements"] + (["Manual Analysis"] if with_manual_analysis else []) + ["Forwarded AoUs"]
    _expect_level(env, levels, "Received AoUs", "requirements", requires = [handlers])

def _received_aou_component_requirements_subject(name, manual_analysis):
    lib = _aou_element(name + "_lib")
    util.helper_target(
        component_requirements,
        name = name + "_comp_req",
        srcs = [_COMP_REQ_MEASURE_SRC],
        deps = [":" + name + "_lib_aous"],
    )
    util.helper_target(
        component,
        name = name + "_component",
        components = [],
        requirements = [":" + name + "_comp_req"],
        tests = [],
    )
    return fixture_dependable_element(
        name + "_de",
        components = [":" + name + "_component"],
        manual_analysis = manual_analysis,
        deps = [lib],
    )

def _received_aou_component_requirements_only_impl(env, target):
    _received_aou_component_requirements_impl(env, target, False)

def _received_aou_component_requirements_only_test(name):
    subject = _received_aou_component_requirements_subject(name, [])
    analysis_test(name = name, impl = _received_aou_component_requirements_only_impl, target = subject)

def _received_aou_component_requirements_both_impl(env, target):
    _received_aou_component_requirements_impl(env, target, True)

def _received_aou_component_requirements_both_test(name):
    subject = _received_aou_component_requirements_subject(name, [_evidence(name + "_evidence")])
    analysis_test(name = name, impl = _received_aou_component_requirements_both_impl, target = subject)

def dependable_element_test_suite(name):
    """Registers the dependable_element analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _validation_bundle_test,
            _validation_bundle_diagrams_test,
            _architecture_json_test,
            _validate_argv_test,
            _no_build_verdicts_test,
            _trlc_checks_argv_test,
            _empty_debug_output_group_test,
            _maturity_release_test,
            _maturity_development_test,
            _coverage_lock_verdict_runfiles_test,
            _de_verdict_argv_test,
            _non_testonly_deps_test,
            _integrity_findings_test,
            _integrity_findings_development_test,
            _development_unit_release_test,
            _development_unit_development_test,
            _development_design_release_test,
            _development_design_development_test,
            _development_unit_design_release_test,
            _development_unit_design_development_test,
            _development_safety_analysis_release_test,
            _development_component_release_test,
            _development_dependency_release_test,
            _verbosity_test,
            _asr_level_test,
            _asr_direct_test,
            _test_traces_test,
            _integration_tests_test,
            _integration_tests_development_test,
            _integration_test_shared_test,
            _nested_coverage_lock_test,
            _nested_and_parent_coverage_lock_test,
            _shared_coverage_lock_test,
            _asr_only_release_test,
            _asr_only_development_test,
            _aou_derived_test,
            _aou_deduplicated_test,
            _aou_none_test,
            _aou_merged_test,
            _aou_forwarding_action_test,
            _no_forwarding_action_test,
            _empty_element_verdict_test,
            _diagram_inputs_test,
            _assessment_config_own_aou_test,
            _assessment_config_no_aou_test,
            _includes_staged_test,
            _two_labels_one_path_test,
            _one_label_one_path_test,
            _rst_and_md_test,
            _component_requirements_collision_test,
            _legacy_provider_test,
            _same_name_labels_test,
            _same_name_components_test,
            _same_design_names_test,
            _toplevel_unit_rejected_test,
            _hierarchy_cap_test,
            _unit_scope_release_test,
            _unit_scope_development_test,
            _manual_analysis_development_test,
            _manual_analysis_release_test,
            _manual_analysis_disabled_test,
            _manual_analysis_feature_layer_test,
            _manual_analysis_missing_output_test,
            _received_aou_manual_analysis_release_test,
            _received_aou_manual_analysis_development_test,
            _received_aou_component_requirements_only_test,
            _received_aou_component_requirements_both_test,
        ],
    )
