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
"""TL2 tests of the unit analysis contract (rules_testing)."""

load("@rules_cc//cc:defs.bzl", "cc_library", "cc_test")
load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "CertifiedScope",
    "SphinxSourcesInfo",
    "UnitInfo",
)
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "test_specification",
    "unit",
    "unit_design",
)

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:docs_layout.bzl", "doc_dir", "doc_path")

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:unit_docs.bzl", "render_unit_page")
load("//lib:analysis.bzl", "argv_of", "doc_dests", "file_content", "flag_value", "verdict_argv")

_UNIT_DESIGN_RST = Label("//lib:fixtures/unit_same_puml/unit_a/design.rst")
_UNIT_DESIGN_PUML = Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")
_LIB_SRC = Label("//analysis/unit:fixture_lib.cc")
_TEST_SRC = Label("//analysis/unit:fixture_test.cc")
_DESIGN_SRC = Label("//lib:fixtures/design.puml")
_SPEC_SRC = Label("//analysis/test_specification:spec.rst")

def _basenames(files):
    return [f.basename for f in files.to_list()]

def _fixture(target, suffix):
    """Label of the fixture `<prefix><suffix>` next to the subject `<prefix>_unit`."""
    return target.label.same_package_label(target.label.name[:-len("_unit")] + suffix)

def _output_prefix(target, dep):
    return "{}_{}_{}".format(target.label.name, dep.package.replace("/", "_"), dep.name)

def _full_unit(name, **kwargs):
    """Unit with a parsed cc_library, a cc_test and a unit_design; returns `<name>_unit`."""
    util.helper_target(cc_library, name = name + "_lib", srcs = [_LIB_SRC])
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    util.helper_target(unit_design, name = name + "_design", static = [_DESIGN_SRC])
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [":" + name + "_design"],
        implementation = [":" + name + "_lib"],
        tests = [":" + name + "_test"],
        **kwargs
    )
    return ":" + name + "_unit"

def _expected_outputs(target):
    lib = _fixture(target, "_lib")
    test = _fixture(target, "_test")
    return struct(
        class_fbs = _output_prefix(target, lib) + "_class_diagram.fbs.bin",
        xml = _output_prefix(target, test) + "_gtest_report_test.xml",
        validation_executable = target.label.name + "_verdict_test",
    )

def _provider_impl(env, target):
    info = target[UnitInfo]
    expected = _expected_outputs(target)
    env.expect.that_str(info.name).equals(target.label.name)
    env.expect.that_str(info.design_name).equals(target.label.name)
    env.expect.that_collection(_basenames(info.unit_design)).contains_exactly(["design.puml"])
    env.expect.that_collection([t.label for t in info.implementation.to_list()]).contains_exactly(
        [_fixture(target, "_lib")],
    )
    env.expect.that_collection(_basenames(info.implementation_class_fbs)).contains_exactly([expected.class_fbs])
    env.expect.that_collection(_basenames(info.tests)).contains_exactly([expected.xml])
    env.expect.that_collection(
        [(r.test_label, r.xml.basename) for r in info.test_results.to_list()],
    ).contains_exactly([(_fixture(target, "_test"), expected.xml)])
    env.expect.that_collection(info.test_specs.to_list()).contains_exactly([])
    env.expect.that_collection(
        [d.unit_label for d in info.dependent_labels.to_list()],
    ).contains_exactly([target.label])
    env.expect.that_str(info.maturity).equals("release")
    env.expect.that_bool(info.validation_log == None).equals(True)
    env.expect.that_collection(
        [action.mnemonic for action in target.actions if action.mnemonic == "UnitValidate"],
    ).contains_exactly([])
    env.expect.that_str(
        target[DefaultInfo].files_to_run.executable.basename,
    ).equals(expected.validation_executable)
    runfiles = target[DefaultInfo].default_runfiles.files.to_list()
    env.expect.that_bool(any([f.basename == "validation_inputs.json" for f in runfiles])).equals(True)
    env.expect.that_bool(any([f.basename == "validation_cli" for f in runfiles])).equals(True)
    argv = verdict_argv(env, target, "validation_cli")
    env.expect.that_str(flag_value(argv, "--profile")).equals("unit")
    env.expect.that_str(flag_value(argv, "--inputs")).contains("validation_inputs.json")
    env.expect.that_collection(argv).contains_none_of(["--warn-on-errors"])
    env.expect.that_collection(argv_of(env, target, "CppAnalyze")).contains_none_of(["--allow-parse-errors"])

def _provider_test(name):
    analysis_test(name = name, impl = _provider_impl, target = _full_unit(name))

def _design_name_impl(env, target):
    env.expect.that_str(target[UnitInfo].design_name).equals("CustomDesign")

def _design_name_test(name):
    analysis_test(
        name = name,
        impl = _design_name_impl,
        target = _full_unit(name, design_name = "CustomDesign"),
    )

def _certified_scope_impl(env, target):
    env.expect.that_collection(target[CertifiedScope].transitive_scopes.to_list()).contains_exactly([
        _fixture(target, "_lib"),
        _fixture(target, "_extra"),
        Label("//:__pkg__"),
        Label("//child:__subpackages__"),
        Label("@score_docs_as_code//x:__pkg__"),
    ])

def _certified_scope_test(name):
    subject = _full_unit(
        name,
        scope = [
            ":" + name + "_extra",
            "//:__pkg__",
            "//child:__subpackages__",
            "@score_docs_as_code//x:__pkg__",
        ],
    )
    analysis_test(name = name, impl = _certified_scope_impl, target = subject)

def _sphinx_sources_impl(env, target):
    expected = _expected_outputs(target)
    sphinx = target[SphinxSourcesInfo]
    directory = doc_dir("unit", target.label)

    # The page and the design diagram; evidence stays out of the documentation provider.
    env.expect.that_collection(sphinx.entries).contains_exactly([doc_path("unit", target.label)])
    env.expect.that_collection(doc_dests(sphinx)).contains_exactly([
        directory + "/design.puml",
        directory + "/index.rst",
    ])
    env.expect.that_collection(
        _basenames(target[DefaultInfo].files),
    ).contains_exactly([expected.validation_executable])

def _sphinx_sources_test(name):
    analysis_test(name = name, impl = _sphinx_sources_impl, target = _full_unit(name))

def _page_impl(env, target):
    env.expect.that_str(file_content(env, target, target.label.name + "_docs/index.rst")).equals(render_unit_page(
        target.label,
        ["design.rst.inc"],
        [_fixture(target, "_impl")],
        [_fixture(target, suffix) for suffix in ["_test_b", "_test_a"]],
        "release",
    ))
    directory = doc_dir("unit", target.label)
    env.expect.that_collection(doc_dests(target[SphinxSourcesInfo])).contains_exactly([
        directory + "/class_diagram.puml",
        directory + "/design.rst.inc",
        directory + "/index.rst",
    ])

# A unit page lists the unit design fragments, implementation targets and test labels, in that order.
def _page_test(name):
    util.helper_target(cc_library, name = name + "_impl")
    util.helper_target(cc_test, name = name + "_test_a", srcs = [_TEST_SRC])
    util.helper_target(cc_test, name = name + "_test_b", srcs = [_TEST_SRC])
    util.helper_target(unit_design, name = name + "_design", static = [_UNIT_DESIGN_PUML, _UNIT_DESIGN_RST])
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [":" + name + "_design"],
        implementation = [":" + name + "_impl"],
        tests = [":" + name + "_test_b", ":" + name + "_test_a"],
    )
    analysis_test(name = name, impl = _page_impl, target = ":" + name + "_unit")

def _test_specs_impl(env, target):
    spec = _fixture(target, "_spec")
    env.expect.that_collection(
        [(s.reference, s.spec_json.basename) for s in target[UnitInfo].test_specs.to_list()],
    ).contains_exactly([
        ("//{}:{}".format(spec.package, spec.name), spec.name + ".test_spec.json"),
    ])

def _test_specs_test(name):
    util.helper_target(test_specification, name = name + "_spec", src = _SPEC_SRC)
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [],
        implementation = [],
        tests = [],
        test_specs = [":" + name + "_spec"],
    )
    analysis_test(name = name, impl = _test_specs_impl, target = ":" + name + "_unit")

def _development_maturity_impl(env, target):
    env.expect.that_str(target[UnitInfo].maturity).equals("development")
    env.expect.that_collection(verdict_argv(env, target, "validation_cli")).contains("--warn-on-errors")
    env.expect.that_collection(argv_of(env, target, "CppAnalyze")).contains("--allow-parse-errors")

def _development_maturity_test(name):
    analysis_test(
        name = name,
        impl = _development_maturity_impl,
        target = _full_unit(name, maturity = "development", allow_parse_errors = False),
    )

def _allow_parse_errors_impl(env, target):
    env.expect.that_str(target[UnitInfo].maturity).equals("release")
    env.expect.that_collection(verdict_argv(env, target, "validation_cli")).contains_none_of(["--warn-on-errors"])
    env.expect.that_collection(argv_of(env, target, "CppAnalyze")).contains("--allow-parse-errors")

def _allow_parse_errors_test(name):
    analysis_test(
        name = name,
        impl = _allow_parse_errors_impl,
        target = _full_unit(name, maturity = "release", allow_parse_errors = True),
    )

def _deprecated_testonly_impl(env, target):
    env.expect.that_str(target[UnitInfo].maturity).equals("release")
    env.expect.that_str(flag_value(verdict_argv(env, target, "validation_cli"), "--profile")).equals("unit")

def _deprecated_testonly_test(name):
    analysis_test(
        name = name,
        impl = _deprecated_testonly_impl,
        target = _full_unit(name, testonly = False),
    )

def _unit_design_sarif_impl(env, target):
    env.expect.that_collection(
        [f.short_path.rpartition("/")[2] for f in target[OutputGroupInfo].sarif.to_list()],
    ).contains_exactly(["static.sarif", "dynamic.sarif"])

def _unit_design_sarif_test(name):
    util.helper_target(
        unit_design,
        name = name + "_design",
        static = [_DESIGN_SRC],
        dynamic = [Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")],
    )
    analysis_test(name = name, impl = _unit_design_sarif_impl, target = ":" + name + "_design")

def unit_test_suite(name):
    """Registers the unit analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _provider_test,
            _design_name_test,
            _certified_scope_test,
            _sphinx_sources_test,
            _page_test,
            _test_specs_test,
            _unit_design_sarif_test,
            _development_maturity_test,
            _allow_parse_errors_test,
            _deprecated_testonly_test,
        ],
    )
