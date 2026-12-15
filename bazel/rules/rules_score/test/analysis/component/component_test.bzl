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
"""TL2 tests of the component traceability config (rules_testing)."""

load("@lobster_capabilities//:capabilities.bzl", "SUPPORTS_DERIVE_GWT_FROM_TEST_NAME")
load("@rules_cc//cc:defs.bzl", "cc_test")
load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "ComponentInfo",
    "ComponentTestCaseCoverageInfo",
    "SphinxSourcesInfo",
)
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "component_requirements_spn", "test_specification", "unit")

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:component_docs.bzl", "render_component_pages")

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:docs_layout.bzl", "doc_path")
load("//lib:analysis.bzl", "doc_dests", "expect_failure_message", "expect_lock_findings_severity", "file_content", "find_action", "flag_value", "lobster_levels", "lobster_sources")
load(
    "//lib:fixtures.bzl",
    "fixture_asr",
    "fixture_component",
    "fixture_component_requirements",
    "fixture_dependable_element",
    "fixture_feature_requirements",
    "fixture_unit",
)

_TEST_SRC = Label("//analysis/unit:fixture_test.cc")
_SPEC_SRC = Label("//analysis/test_specification:spec.rst")
_COVERAGE_LOCK = Label("//lib:fixtures/test_case_coverage.lock.yaml")

# Actions registered by lobster subrules carry no mnemonic.
_LOBSTER = "Action"

def _config(env, target):
    return lobster_levels(env, target, target.label.name + "_traceability_config.yaml")

def _asr_via_feature_impl(env, target):
    config = _config(env, target)
    env.expect.that_str(lobster_sources(config["Assumed System Requirements"])).contains("asr.lobster")
    env.expect.that_bool("asr.lobster" in lobster_sources(config["Feature Requirements"])).equals(False)

def _asr_via_feature_test(name):
    asr = fixture_asr(name + "_asr")
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    subject = fixture_component(name + "_subject", requirements = [feat])
    analysis_test(name = name, impl = _asr_via_feature_impl, target = subject)

def _asr_via_nested_feature_impl(env, target):
    env.expect.that_str(lobster_sources(_config(env, target)["Assumed System Requirements"])).contains("asr.lobster")

def _asr_via_nested_feature_test(name):
    asr = fixture_asr(name + "_asr")
    base = fixture_feature_requirements(name + "_base", deps = [asr])
    top = fixture_feature_requirements(name + "_top", deps = [base])
    subject = fixture_component(name + "_subject", requirements = [top])
    analysis_test(name = name, impl = _asr_via_nested_feature_impl, target = subject)

def _asr_direct_impl(env, target):
    config = _config(env, target)
    env.expect.that_str(lobster_sources(config["Assumed System Requirements"])).contains("asr.lobster")
    env.expect.that_str(lobster_sources(config["Feature Requirements"])).equals("")
    report = find_action(env, target, _LOBSTER, target.label.name + "_report.json")
    if report != None:
        env.expect.that_collection(_basenames(report.inputs)).contains(_prefix(target) + "_asr.lobster")

def _asr_direct_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    subject = fixture_component(name + "_subject", requirements = [comp_req, asr])
    analysis_test(name = name, impl = _asr_direct_impl, target = subject)

def _subtree_report_impl(env, target):
    config = _config(env, target)
    for requirement in ["_comp_req.lobster", "_nested_req.lobster"]:
        env.expect.that_str(lobster_sources(config["Component Requirements"])).contains(_prefix(target) + requirement)
    env.expect.that_str(lobster_sources(config["Feature Requirements"])).contains(_prefix(target) + "_feat.lobster")
    env.expect.that_str(lobster_sources(config["Unit Test"])).contains(target.label.name + "_unit_tests.lobster")
    for level in ["Unit Test", "Integration Test"]:
        env.expect.that_collection(config[level].get("trace-to", [])).contains_exactly(["Component Requirements"])
    env.expect.that_collection(config["Component Requirements"].get("requires", [])).contains_exactly(
        [["Unit Test", "Integration Test"], ["Architecture"]],
    )

# The report covers nested components, and requirements and tests trace to each other.
def _subtree_report_test(name):
    asr = fixture_asr(name + "_asr")
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    nested = fixture_component(
        name + "_nested",
        requirements = [fixture_component_requirements(name + "_nested_req", deps = [asr]), feat],
    )
    subject = fixture_component(
        name + "_subject",
        requirements = [fixture_component_requirements(name + "_comp_req", deps = [asr])],
        components = [nested],
    )
    analysis_test(name = name, impl = _subtree_report_impl, target = subject)

def _report_without_requirements_impl(env, target):
    config = _config(env, target)
    for level in ["Unit Test", "Integration Test"]:
        env.expect.that_bool("trace-to" in config[level]).equals(False)
    env.expect.that_bool("requires" in config["Component Requirements"]).equals(False)

def _report_without_requirements_test(name):
    subject = fixture_component(name + "_subject")
    analysis_test(name = name, impl = _report_without_requirements_impl, target = subject)

def _basenames(files):
    return [f.basename for f in files.to_list()]

def _prefix(target):
    """Test name of a `<test>_subject` target."""
    return target.label.name[:-len("_subject")]

def _fixture(target, suffix):
    return target.label.same_package_label(_prefix(target) + suffix)

def _unit_with_test(name):
    """Unit `<name>_unit` with the cc_test `<name>_test`."""
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [],
        implementation = [],
        tests = [":" + name + "_test"],
    )
    return ":" + name + "_unit"

def _gtest_xml(target):
    """Report of `<test>_test` run by the unit `<test>_unit`."""
    test = _fixture(target, "_test")
    return "{}_unit_{}_{}_gtest_report_test.xml".format(_prefix(target), test.package.replace("/", "_"), test.name)

def _provider_impl(env, target):
    info = target[ComponentInfo]
    comp_req = _prefix(target) + "_comp_req.lobster"
    env.expect.that_str(info.name).equals(target.label.name)
    env.expect.that_str(info.design_name).equals(target.label.name)
    env.expect.that_collection(_basenames(info.requirements)).contains_exactly([comp_req])
    env.expect.that_collection(_basenames(info.requirements_transitive)).contains_exactly([comp_req])
    env.expect.that_collection([f.basename for f in info.requirements_trlc.to_list() if f.extension == "trlc"]).contains_exactly(
        ["asr.trlc", "comp_req_direct_asr.trlc", "feat.trlc"],
    )
    env.expect.that_collection([c.label for c in info.components.to_list()]).contains_exactly([_fixture(target, "_unit")])
    env.expect.that_collection(_basenames(info.tests)).contains_exactly([target.label.name + ".lobster"])
    env.expect.that_collection(
        [(r.test_label, r.xml.basename) for r in info.test_results.to_list()],
    ).contains_exactly([(_fixture(target, "_test"), _gtest_xml(target))])
    env.expect.that_collection(_basenames(info.architecture)).contains_exactly(
        [target.label.name + "_architecture.lobster"],
    )
    env.expect.that_collection(
        [d.unit_label for d in info.dependent_labels.to_list()],
    ).contains_exactly([_fixture(target, "_unit")])

def _provider_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    subject = fixture_component(
        name + "_subject",
        components = [_unit_with_test(name)],
        requirements = [comp_req, feat],
    )
    analysis_test(name = name, impl = _provider_impl, target = subject)

def _component_dests(label, groups):
    """Returns the files of the component pages of `label` with these group pages."""
    return [doc_path("component", label, page) + ".rst" for page in ["index"] + groups]

def _sphinx_sources_impl(env, target):
    comp_req = _fixture(target, "_comp_req")
    page = doc_path("component", target.label)
    sphinx = target[SphinxSourcesInfo]

    # Upstream feature/ASR documents are rendered once by the dependable_element.
    env.expect.that_collection(sphinx.entries).contains_exactly([page])
    env.expect.that_collection(doc_dests(sphinx)).contains_exactly(_component_dests(target.label, ["requirements", "units"]) + [
        doc_path("component_requirements", comp_req, comp_req.name) + ".rst",
        doc_path("component_requirements", comp_req, comp_req.name) + ".rst.inc",
        doc_path("unit", _fixture(target, "_unit")) + ".rst",
    ])

def _sphinx_sources_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    subject = fixture_component(
        name + "_subject",
        components = [fixture_unit(name + "_unit")],
        requirements = [comp_req, feat, asr],
    )
    analysis_test(name = name, impl = _sphinx_sources_impl, target = subject)

def _page_impl(env, target):
    comp_req = _fixture(target, "_comp_req")
    nested_req = _fixture(target, "_nested_req")
    nested = _fixture(target, "_nested")
    unit_a = _fixture(target, "_unit_a")
    env.expect.that_str(file_content(env, target, target.label.name + "_docs/index.rst")).equals(render_component_pages(
        target.label,
        [doc_path("component_requirements", comp_req, comp_req.name)],
        [doc_path("component", nested)],
        [doc_path("unit", unit_a)],
        False,
        doc_path("component", target.label),
        "release",
    )["index.rst"])
    own = _component_dests(target.label, ["requirements", "subcomponents", "units"])
    below = _component_dests(nested, ["requirements", "units"])
    env.expect.that_collection(doc_dests(target[SphinxSourcesInfo])).contains_exactly(own + below + [
        doc_path("component_requirements", comp_req, comp_req.name) + ".rst",
        doc_path("component_requirements", nested_req, nested_req.name) + ".rst",
        doc_path("component_requirements", comp_req, comp_req.name) + ".rst.inc",
        doc_path("component_requirements", nested_req, nested_req.name) + ".rst.inc",
        doc_path("unit", unit_a) + ".rst",
        doc_path("unit", _fixture(target, "_unit_b")) + ".rst",
    ])

# A component page lists its own requirements, nested components and units; its subtree holds everything below.
def _page_test(name):
    asr = fixture_asr(name + "_asr")
    nested = fixture_component(
        name + "_nested",
        components = [fixture_unit(name + "_unit_b")],
        requirements = [fixture_component_requirements(name + "_nested_req", deps = [asr])],
    )
    subject = fixture_component(
        name + "_subject",
        requirements = [fixture_component_requirements(name + "_comp_req", deps = [asr])],
        components = [fixture_unit(name + "_unit_a"), nested],
    )
    analysis_test(name = name, impl = _page_impl, target = subject)

def _coverage_lock_impl(env, target):
    coverage = target.label.name + "/test_case_coverage.lobster"
    env.expect.that_collection(_basenames(target[DefaultInfo].files)).contains_exactly([
        target.label.name + "_report.json",
        target.label.name + "_report.html",
    ])
    env.expect.that_collection(_basenames(target[DefaultInfo].default_runfiles.files)).contains("test_case_coverage.findings.txt")
    info = target[ComponentTestCaseCoverageInfo]
    env.expect.that_collection([f.short_path.removeprefix(target.label.package + "/") for f in info.coverage_lobster_files.to_list()]).contains_exactly([coverage])
    env.expect.that_str(info.test_case_coverage_lock_file.short_path).equals(
        _COVERAGE_LOCK.package + "/" + _COVERAGE_LOCK.name,
    )
    env.expect.that_str(info.gtest_lobster_file.basename).equals(target.label.name + ".lobster")

    # The page links to the coverage page of the traceability report.
    env.expect.that_str(file_content(env, target, target.label.name + "_docs/index.rst")).equals(render_component_pages(
        target.label,
        [],
        [],
        [],
        True,
        doc_path("component", target.label),
        "release",
    )["index.rst"])

def _coverage_lock_test(name):
    subject = fixture_component(name + "_subject", with_coverage_lock = True)
    analysis_test(name = name, impl = _coverage_lock_impl, target = subject)

def _no_coverage_lock_impl(env, target):
    info = target[ComponentTestCaseCoverageInfo]
    env.expect.that_bool(info.test_case_coverage_lock_file == None).equals(True)
    env.expect.that_collection(info.coverage_lobster_files.to_list()).contains_exactly([])
    env.expect.that_collection([a.mnemonic for a in target.actions]).contains_none_of(["ComponentTestCaseCoverageLockCheck"])

def _no_coverage_lock_test(name):
    analysis_test(name = name, impl = _no_coverage_lock_impl, target = fixture_component(name + "_subject"))

def _gtest_lobster_impl(env, target):
    gtest_lobster = target.label.name + ".lobster"
    action = find_action(env, target, _LOBSTER, gtest_lobster)
    if action == None:
        return
    env.expect.that_bool("--derive-gwt-from-test-name" in action.argv).equals(SUPPORTS_DERIVE_GWT_FROM_TEST_NAME)
    env.expect.that_str(flag_value(action.argv, "--out")).equals(target[ComponentInfo].tests.to_list()[0].path)
    env.expect.that_collection(_basenames(action.inputs)).contains(_gtest_xml(target))

def _gtest_lobster_test(name):
    subject = fixture_component(name + "_subject", components = [_unit_with_test(name)])
    analysis_test(name = name, impl = _gtest_lobster_impl, target = subject)

def _requirements_transitive_impl(env, target):
    own = _prefix(target) + "_comp_req.lobster"
    nested = _prefix(target) + "_nested_comp_req.lobster"
    info = target[ComponentInfo]
    env.expect.that_collection(_basenames(info.requirements)).contains_exactly([own])
    env.expect.that_collection(_basenames(info.requirements_transitive)).contains_exactly([own, nested])

def _requirements_transitive_test(name):
    asr = fixture_asr(name + "_asr")
    nested = fixture_component(
        name + "_nested",
        requirements = [fixture_component_requirements(name + "_nested_comp_req", deps = [asr])],
    )
    subject = fixture_component(
        name + "_subject",
        components = [nested],
        requirements = [fixture_component_requirements(name + "_comp_req", deps = [asr])],
    )
    analysis_test(name = name, impl = _requirements_transitive_impl, target = subject)

def _spn_requirements_transitive_impl(env, target):
    own = _prefix(target) + "_comp_req.lobster"
    nested = _prefix(target) + "_nested_comp_req_needs.lobster"
    info = target[ComponentInfo]
    env.expect.that_collection(_basenames(info.requirements)).contains_exactly([own])
    env.expect.that_collection(_basenames(info.requirements_transitive)).contains_exactly([own, nested])

def _spn_requirements_transitive_test(name):
    asr = fixture_asr(name + "_asr")
    util.helper_target(
        component_requirements_spn,
        name = name + "_nested_comp_req",
        comp_id = "comp__other",
        needs = ["//lib:fixtures/needs.json"],
    )
    nested = fixture_component(name + "_nested", requirements = [":" + name + "_nested_comp_req"])
    subject = fixture_component(
        name + "_subject",
        components = [nested],
        requirements = [fixture_component_requirements(name + "_comp_req", deps = [asr])],
    )
    analysis_test(name = name, impl = _spn_requirements_transitive_impl, target = subject)

def _shared_test_target_impl(env, target):
    actions = [a for a in target.actions if a.argv and a.argv[0].endswith("lobster-gtest")]
    env.expect.that_collection(actions).has_size(1)
    if len(actions) != 1:
        return
    reports = [f.basename for f in actions[0].inputs.to_list() if f.basename.endswith(".xml")]
    env.expect.that_collection(reports).has_size(1)

def _shared_units(name):
    """Units `<name>_unit_a` and `<name>_unit_b` that share the cc_test `<name>_test`."""
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    for key in ["a", "b"]:
        util.helper_target(
            unit,
            name = "{}_unit_{}".format(name, key),
            unit_design = [],
            implementation = [],
            tests = [":" + name + "_test"],
        )
    return [":{}_unit_{}".format(name, key) for key in ["a", "b"]]

# A test target shared by several units is reported once.
def _shared_test_target_component_test(name):
    subject = fixture_component(name + "_subject", components = _shared_units(name))
    analysis_test(name = name, impl = _shared_test_target_impl, target = subject)

def _shared_test_target_siblings_test(name):
    unit_a, unit_b = _shared_units(name)
    subject = fixture_dependable_element(
        name + "_de",
        components = [
            fixture_component(name + "_sibling_a", components = [unit_a]),
            fixture_component(name + "_sibling_b", components = [unit_b]),
        ],
    )
    analysis_test(name = name, impl = _shared_test_target_impl, target = subject)

def _shared_test_target_nested_test(name):
    unit_a, unit_b = _shared_units(name)
    child = fixture_component(name + "_child", components = [unit_b])
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_parent", components = [unit_a, child])],
    )
    analysis_test(name = name, impl = _shared_test_target_impl, target = subject)

def _integration_tests_impl(env, target):
    integration_lobster = target.label.name + ".integration_tests.lobster"
    info = target[ComponentInfo]
    env.expect.that_collection(_basenames(info.integration_tests)).contains_exactly([integration_lobster])
    env.expect.that_collection(
        [r.test_label for r in info.integration_test_results.to_list()],
    ).contains_exactly([_fixture(target, "_test")])
    lobster_file = target[ComponentTestCaseCoverageInfo].integration_test_lobster_file
    env.expect.that_str(lobster_file.basename).equals(integration_lobster)
    env.expect.that_str(lobster_sources(_config(env, target).get("Integration Test", {}))).contains(lobster_file.path)

def _integration_tests_test(name):
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    subject = fixture_component(name + "_subject", tests = [":" + name + "_test"])
    analysis_test(name = name, impl = _integration_tests_impl, target = subject)

def _integration_test_is_unit_test_impl(env, target):
    expect_failure_message(
        env,
        target,
        "{}: test {} is listed both as a unit test and as a component test.".format(
            target.label,
            _fixture(target, "_test"),
        ),
    )

def _integration_test_is_unit_test_test(name):
    subject = fixture_component(
        name + "_subject",
        components = [_unit_with_test(name)],
        tests = [":" + name + "_test"],
    )
    analysis_test(name = name, impl = _integration_test_is_unit_test_impl, target = subject, expect_failure = True)

def _maturity_development_impl(env, target):
    script = file_content(env, target, target.label.name + "_lobster_ci_test_executable")
    env.expect.that_str(script).contains("warn_step 'WARNING: lobster traceability check failed (maturity=development)'")

def _maturity_development_test(name):
    subject = fixture_component(name + "_subject", maturity = "development")
    analysis_test(name = name, impl = _maturity_development_impl, target = subject)

def _maturity_release_impl(env, target):
    script = file_content(env, target, target.label.name + "_lobster_ci_test_executable")
    env.expect.that_str(script).contains("lobster-ci-report")
    env.expect.that_bool("maturity=development" in script).equals(False)

def _maturity_release_test(name):
    analysis_test(name = name, impl = _maturity_release_impl, target = fixture_component(name + "_subject"))

def _update_integration_env_impl(env, target):
    environment = target[RunEnvironmentInfo].environment
    env.expect.that_str(environment["TEST_CASE_COVERAGE_INTEGRATION_TEST_LOBSTER"]).contains(".integration_tests.lobster")

def _update_integration_env_test(name):
    # A real googletest: the .update runfiles build the report.
    fixture_component(name + "_subject", tests = ["//lib/tl3:test_unit_tests"], with_coverage_lock = True)
    analysis_test(name = name, impl = _update_integration_env_impl, target = ":" + name + "_subject.update")

def _non_executable_test_release_impl(env, target):
    expect_failure_message(env, target, "has no executable")

def _non_executable_test_release_test(name):
    util.helper_target(native.filegroup, name = name + "_files", srcs = [_TEST_SRC, _SPEC_SRC])
    subject = fixture_component(name + "_subject", tests = [":" + name + "_files"])
    analysis_test(name = name, impl = _non_executable_test_release_impl, target = subject, expect_failure = True)

def _non_executable_test_development_impl(env, target):
    env.expect.that_collection(target[ComponentInfo].integration_test_results.to_list()).contains_exactly([])
    env.expect.that_bool(target[ComponentTestCaseCoverageInfo].integration_test_lobster_file == None).equals(True)

def _non_executable_test_development_test(name):
    util.helper_target(native.filegroup, name = name + "_files", srcs = [_TEST_SRC, _SPEC_SRC])
    subject = fixture_component(name + "_subject", tests = [":" + name + "_files"], maturity = "development")
    analysis_test(name = name, impl = _non_executable_test_development_impl, target = subject)

def _test_specs_impl(env, target):
    spec = _fixture(target, "_spec")
    env.expect.that_collection(
        [(s.reference, s.spec_json.basename) for s in target[ComponentTestCaseCoverageInfo].test_specs.to_list()],
    ).contains_exactly([
        ("//{}:{}".format(spec.package, spec.name), spec.name + ".test_spec.json"),
    ])

def _test_specs_test(name):
    util.helper_target(test_specification, name = name + "_spec", src = _SPEC_SRC)
    subject = fixture_component(name + "_subject", test_specs = [":" + name + "_spec"])
    analysis_test(name = name, impl = _test_specs_impl, target = subject)

def _coverage_contract_impl(env, target, maturity):
    expect_lock_findings_severity(env, target, maturity)
    action = find_action(env, target, "ComponentTestCaseCoverageLockCheck")
    if action == None:
        return
    prefix = "{}/{}/test_case_coverage".format(target.label.package, target.label.name)
    env.expect.that_collection(action.argv).contains("--findings-output")
    env.expect.that_collection(action.argv).contains_none_of(["--allow-check-failures"])
    env.expect.that_str(action.env["TEST_CASE_COVERAGE_LABEL"]).equals(str(target.label))
    env.expect.that_str(action.env["TEST_CASE_COVERAGE_PACKAGE"]).equals("//" + target.label.package)
    env.expect.that_str(action.env["TEST_CASE_COVERAGE_LOBSTER_MANIFEST"]).contains(prefix + ".manifest.txt")
    env.expect.that_str(action.env["TEST_CASE_COVERAGE_SPEC_MANIFEST"]).contains(prefix + ".spec_manifest.txt")
    env.expect.that_str(action.env["TEST_CASE_COVERAGE_LOBSTER_OUTPUT"]).contains(prefix + ".lobster")
    env.expect.that_str(action.env["TEST_CASE_COVERAGE_LOCK_FILE"]).contains("test_case_coverage.lock.yaml")
    env.expect.that_collection([f.basename for f in action.inputs.to_list()]).contains("test_case_coverage.lock.yaml")
    env.expect.that_collection([f.short_path for f in action.outputs.to_list()]).contains_exactly([
        prefix + ".lobster",
        prefix + ".findings.txt",
    ])
    env.expect.that_str(file_content(env, target, "test_case_coverage.manifest.txt")).equals(
        "bazel-out/k8-fastbuild/bin/{}/{}.lobster\n".format(target.label.package, _fixture(target, "_comp_req").name),
    )

def _coverage_contract_subject(name, maturity):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    return fixture_component(name + "_subject", requirements = [comp_req], with_coverage_lock = True, maturity = maturity)

def _coverage_contract_release_impl(env, target):
    _coverage_contract_impl(env, target, "release")

def _coverage_contract_release_test(name):
    analysis_test(name = name, impl = _coverage_contract_release_impl, target = _coverage_contract_subject(name, "release"))

def _coverage_contract_development_impl(env, target):
    _coverage_contract_impl(env, target, "development")

def _coverage_contract_development_test(name):
    analysis_test(name = name, impl = _coverage_contract_development_impl, target = _coverage_contract_subject(name, "development"))

def _coverage_lock_integration_impl(env, target):
    action = find_action(env, target, "ComponentTestCaseCoverageLockCheck")
    if action == None:
        return
    lobster = action.env["TEST_CASE_COVERAGE_INTEGRATION_TEST_LOBSTER"]
    env.expect.that_str(lobster).contains(".integration_tests.lobster")
    env.expect.that_collection([f.path for f in action.inputs.to_list()]).contains(lobster)

def _coverage_lock_integration_test(name):
    # A real googletest: the lock check action consumes its report.
    subject = fixture_component(name + "_subject", with_coverage_lock = True, tests = ["//lib/tl3:test_unit_tests"])
    analysis_test(name = name, impl = _coverage_lock_integration_impl, target = subject)

def _nested_coverage_impl(env, target):
    env.expect.that_collection([f.short_path.removeprefix(target.label.package + "/") for f in target[ComponentTestCaseCoverageInfo].coverage_lobster_files.to_list()]).contains_exactly([
        _fixture(target, "_nested").name + "/test_case_coverage.lobster",
    ])
    env.expect.that_collection([a.mnemonic for a in target.actions]).contains_none_of(["ComponentTestCaseCoverageLockCheck"])

# A parent without a lock forwards the coverage of its nested component.
def _nested_coverage_test(name):
    nested = fixture_component(name + "_nested", with_coverage_lock = True, maturity = "development")
    subject = fixture_component(name + "_subject", components = [nested])
    analysis_test(name = name, impl = _nested_coverage_impl, target = subject)

def component_test_suite(name):
    """Registers the component analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _asr_via_feature_test,
            _asr_via_nested_feature_test,
            _asr_direct_test,
            _subtree_report_test,
            _report_without_requirements_test,
            _provider_test,
            _sphinx_sources_test,
            _page_test,
            _coverage_lock_test,
            _no_coverage_lock_test,
            _coverage_contract_release_test,
            _coverage_contract_development_test,
            _coverage_lock_integration_test,
            _nested_coverage_test,
            _gtest_lobster_test,
            _requirements_transitive_test,
            _spn_requirements_transitive_test,
            _shared_test_target_component_test,
            _shared_test_target_siblings_test,
            _shared_test_target_nested_test,
            _integration_tests_test,
            _integration_test_is_unit_test_test,
            _maturity_development_test,
            _maturity_release_test,
            _update_integration_env_test,
            _non_executable_test_release_test,
            _non_executable_test_development_test,
            _test_specs_test,
        ],
    )
