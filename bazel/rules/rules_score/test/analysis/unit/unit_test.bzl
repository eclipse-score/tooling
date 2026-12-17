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
load("@score_tooling//cpp/libclang:cpp_parser.bzl", "cpp_parser_outputs_aspect")
load("//lib:analysis.bzl", "argv_of", "doc_dests", "file_content", "find_action", "flag_value", "inputs_of", "outputs_of", "verdict_argv")

_UNIT_DESIGN_RST = Label("//lib:fixtures/unit_same_puml/unit_a/design.rst")
_UNIT_DESIGN_PUML = Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")
_LIB_SRC = Label("//analysis/unit:fixture_lib.cc")
_LIB_HDR = Label("//analysis/unit:fixture_lib.h")
_TEXTUAL_HDR = Label("//analysis/unit:fixture_textual.inc")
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

def _parse_output(lib, mode):
    return "{}_cpp_parser_{}_class_diagram.fbs.bin".format(lib.name, mode)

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
        class_fbs = _parse_output(lib, "strict"),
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

def _additional_scope_impl(env, target):
    env.expect.that_collection(target[CertifiedScope].transitive_scopes.to_list()).contains_exactly([
        _fixture(target, "_lib"),
        _fixture(target, "_extra"),
        Label("//:__pkg__"),
        Label("//child:__subpackages__"),
        Label("//:__subpackages__"),
        Label("@score_docs_as_code//x:__pkg__"),
        Label("@score_docs_as_code//:__subpackages__"),
    ])

def _additional_scope_test(name):
    util.helper_target(cc_library, name = name + "_extra", srcs = [_LIB_SRC])
    util.helper_target(native.alias, name = name + "_extra_alias", actual = ":" + name + "_extra")
    subject = _full_unit(
        name,
        additional_scope_targets = [":" + name + "_extra_alias"],
        additional_scope_packages = [
            "//",
            "//child/...",
            "//...",
            "@score_docs_as_code//x",
            "@score_docs_as_code//...",
        ],
    )
    analysis_test(name = name, impl = _additional_scope_impl, target = subject)

def _sphinx_sources_impl(env, target):
    expected = _expected_outputs(target)
    sphinx = target[SphinxSourcesInfo]
    directory = doc_dir("unit", target.label)

    # The page, the design diagram and the test cases; evidence stays out of the documentation provider.
    env.expect.that_collection(sphinx.entries).contains_exactly([doc_path("unit", target.label)])
    env.expect.that_collection(doc_dests(sphinx)).contains_exactly([
        directory + "/design.puml",
        directory + "/design.puml.score.svg",
        directory + "/index.rst",
        directory + "/tests.rst.inc",
    ])

    # The deprecated fields still tell pages without a toctree entry from the other files.
    env.expect.that_collection(_basenames(sphinx.srcs)).contains_exactly(["design.puml", "design.puml.score.svg", "index.rst", "tests.rst.inc"])
    env.expect.that_collection(_basenames(sphinx.aux_srcs)).contains_exactly([])
    env.expect.that_collection(
        _basenames(target[DefaultInfo].files),
    ).contains_exactly([expected.validation_executable])

def _sphinx_sources_test(name):
    analysis_test(name = name, impl = _sphinx_sources_impl, target = _full_unit(name))

def _page_impl(env, target):
    impl = _fixture(target, "_impl")
    tests = [_fixture(target, suffix) for suffix in ["_test_b", "_test_a"]]
    env.expect.that_str(file_content(env, target, target.label.name + "_docs/index.rst")).equals(render_unit_page(
        target.label,
        ["design.rst.inc"],
        [struct(
            label = impl,
            kind = "cc",
            sources = ["analysis/unit/fixture_lib.cc"],
            headers = [
                "analysis/unit/fixture_lib.h",
                "analysis/unit/{}_generated.h".format(target.label.name[:-len("_unit")]),
            ],
        )],
        "tests.rst.inc",
        "release",
    ))
    directory = doc_dir("unit", target.label)
    env.expect.that_collection(doc_dests(target[SphinxSourcesInfo])).contains_exactly([
        directory + "/class_diagram.puml",
        directory + "/class_diagram.puml.score.svg",
        directory + "/design.rst.inc",
        directory + "/index.rst",
        directory + "/tests.rst.inc",
    ])

    # The page lists the test cases of one gtest.lobster, built from the reports of all the unit's tests.
    lobster = target.label.name + ".lobster"
    gtest_action = find_action(env, target, "Action", lobster)
    env.expect.that_collection(
        [f.basename for f in gtest_action.inputs.to_list() if f.extension == "xml"],
    ).contains_exactly([_output_prefix(target, test) + "_gtest_report_test.xml" for test in tests])
    argv = argv_of(env, target, "UnitTestsPage")
    env.expect.that_str(flag_value(argv, "--lobster")).contains(lobster)
    env.expect.that_str(flag_value(argv, "--out")).contains("tests.rst.inc")
    env.expect.that_collection(argv).contains_none_of(["--test"])

# A unit page lists the unit design fragments, implementation targets and the test cases, in that
# order.
def _page_test(name):
    util.helper_target(native.genrule, name = name + "_gen", outs = [name + "_generated.h"], cmd = "touch $@")
    util.helper_target(cc_library, name = name + "_impl", srcs = [_LIB_SRC], hdrs = [_LIB_HDR, name + "_generated.h"])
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

def _headers_impl(env, target):
    page = file_content(env, target, target.label.name + "_docs/index.rst")
    env.expect.that_bool(page.count("analysis/unit/fixture_lib.h")).equals(1)
    env.expect.that_str(page).contains("analysis/unit/fixture_textual.inc")
    env.expect.that_bool("_virtual_includes" in page).equals(False)

# A header is listed once, by its path in the repository, also under `include_prefix`; a textual header counts as a header.
def _headers_test(name):
    util.helper_target(
        cc_library,
        name = name + "_impl",
        srcs = [_LIB_SRC],
        hdrs = [_LIB_HDR],
        textual_hdrs = [_TEXTUAL_HDR],
        include_prefix = "prefixed",
    )
    util.helper_target(unit_design, name = name + "_design", static = [_UNIT_DESIGN_PUML])
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [":" + name + "_design"],
        implementation = [":" + name + "_impl"],
        tests = [],
    )
    analysis_test(name = name, impl = _headers_impl, target = ":" + name + "_unit")

def _same_names_impl(env, target):
    # Same-named files of different directories keep their directory; the names stay unique per file.
    directory = doc_dir("unit", target.label)
    env.expect.that_collection(doc_dests(target[SphinxSourcesInfo])).contains_exactly([
        directory + "/index.rst",
        directory + "/unit_a/class_diagram.puml",
        directory + "/unit_a/class_diagram.puml.score.svg",
        directory + "/unit_a/design.rst.inc",
        directory + "/unit_b/class_diagram.puml",
        directory + "/unit_b/class_diagram.puml.score.svg",
        directory + "/unit_b/design.rst.inc",
    ])

# Design files of one name in two directories are staged below their directories.
def _same_names_test(name):
    util.helper_target(
        unit_design,
        name = name + "_design",
        static = [
            Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml"),
            Label("//lib:fixtures/unit_same_puml/unit_a/design.rst"),
            Label("//lib:fixtures/unit_same_puml/unit_b/class_diagram.puml"),
            Label("//lib:fixtures/unit_same_puml/unit_b/design.rst"),
        ],
    )
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [":" + name + "_design"],
        implementation = [],
        tests = [],
    )
    analysis_test(name = name, impl = _same_names_impl, target = ":" + name + "_unit")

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
    env.expect.that_collection(_basenames(target[UnitInfo].implementation_class_fbs)).contains_exactly(
        [_parse_output(_fixture(target, "_lib"), "lenient")],
    )

def _development_maturity_test(name):
    analysis_test(
        name = name,
        impl = _development_maturity_impl,
        target = _full_unit(name, maturity = "development", allow_parse_errors = False),
    )

def _allow_parse_errors_impl(env, target):
    env.expect.that_str(target[UnitInfo].maturity).equals("release")
    env.expect.that_collection(verdict_argv(env, target, "validation_cli")).contains_none_of(["--warn-on-errors"])
    env.expect.that_collection(_basenames(target[UnitInfo].implementation_class_fbs)).contains_exactly(
        [_parse_output(_fixture(target, "_lib"), "lenient")],
    )

def _allow_parse_errors_test(name):
    analysis_test(
        name = name,
        impl = _allow_parse_errors_impl,
        target = _full_unit(name, maturity = "release", allow_parse_errors = True),
    )

def _shared_parse_impl(env, targets):
    paths = {
        key: [f.path for f in unit[UnitInfo].implementation_class_fbs.to_list()]
        for key, unit in {
            "strict_a": targets.strict_a,
            "strict_b": targets.strict_b,
            "lenient": targets.lenient,
        }.items()
    }
    env.expect.that_collection(paths["strict_a"]).has_size(1)
    env.expect.that_collection(paths["strict_b"]).contains_exactly(paths["strict_a"])
    env.expect.that_collection(paths["lenient"]).has_size(1)
    env.expect.that_collection(paths["lenient"]).contains_none_of(paths["strict_a"])

def _shared_parse_test(name):
    util.helper_target(cc_library, name = name + "_lib", srcs = [_LIB_SRC])
    for suffix, kwargs in [
        ("strict_a", {}),
        ("strict_b", {}),
        ("lenient", {"allow_parse_errors": True}),
    ]:
        util.helper_target(
            unit,
            name = "{}_{}".format(name, suffix),
            unit_design = [],
            implementation = [":" + name + "_lib"],
            tests = [],
            **kwargs
        )
    analysis_test(
        name = name,
        impl = _shared_parse_impl,
        targets = {
            "lenient": ":" + name + "_lenient",
            "strict_a": ":" + name + "_strict_a",
            "strict_b": ":" + name + "_strict_b",
        },
    )

def _parser_actions_impl(env, target):
    strict = argv_of(env, target, "CppAnalyze", _parse_output(target.label, "strict"))
    lenient = argv_of(env, target, "CppAnalyze", _parse_output(target.label, "lenient"))
    env.expect.that_collection(strict).contains("--class-fbs-output")
    env.expect.that_collection(strict).contains_none_of(["--allow-parse-errors"])
    env.expect.that_collection(lenient).contains("--allow-parse-errors")

def _parser_actions_test(name):
    util.helper_target(cc_library, name = name + "_lib", srcs = [_LIB_SRC])
    analysis_test(
        name = name,
        impl = _parser_actions_impl,
        target = ":" + name + "_lib",
        extra_target_under_test_aspects = [cpp_parser_outputs_aspect],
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
    ).contains_exactly(["static.sarif", "dynamic.sarif", "static_render.sarif", "dynamic_render.sarif"])

def _unit_design_sarif_test(name):
    util.helper_target(
        unit_design,
        name = name + "_design",
        static = [_DESIGN_SRC],
        dynamic = [Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")],
    )
    analysis_test(name = name, impl = _unit_design_sarif_impl, target = ":" + name + "_design")

def _unit_design_drawn_impl(env, target):
    svgs = ["design.puml.score.svg", "class_diagram.puml.score.svg"]
    env.expect.that_collection(
        [f.basename for f in target[OutputGroupInfo].score_svg.to_list()],
    ).contains_exactly(svgs)
    env.expect.that_collection(
        [dest for dest in doc_dests(target[SphinxSourcesInfo]) if dest.endswith(".svg")],
    ).contains_exactly([
        dest + ".score.svg"
        for dest in doc_dests(target[SphinxSourcesInfo])
        if dest.endswith(".puml")
    ])

    # One action per view, drawing the diagrams of that view; the views share the layout, so
    # the inputs hold the diagrams of both.
    inputs = [f.basename for f in inputs_of(env, target, "DiagramRender", "design.puml.score.svg")]
    env.expect.that_collection([n for n in inputs if n.endswith((".puml", ".rst")) and n != "fta_metamodel.puml"]).contains_exactly(["design.puml", "class_diagram.puml"])
    env.expect.that_collection(
        [f.basename for f in outputs_of(env, target, "DiagramRender", "class_diagram.puml.score.svg")],
    ).contains_exactly(["class_diagram.puml.score.svg", "dynamic_render.sarif"])

def _unit_design_drawn_test(name):
    util.helper_target(
        unit_design,
        name = name + "_design",
        static = [_DESIGN_SRC, _UNIT_DESIGN_RST],
        dynamic = [Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")],
    )
    analysis_test(name = name, impl = _unit_design_drawn_impl, target = ":" + name + "_design")

def unit_test_suite(name):
    """Registers the unit analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _provider_test,
            _design_name_test,
            _certified_scope_test,
            _additional_scope_test,
            _sphinx_sources_test,
            _page_test,
            _headers_test,
            _same_names_test,
            _test_specs_test,
            _unit_design_sarif_test,
            _unit_design_drawn_test,
            _development_maturity_test,
            _allow_parse_errors_test,
            _shared_parse_test,
            _parser_actions_test,
            _deprecated_testonly_test,
        ],
    )
