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
"""TL2 tests of the safety_analysis and fault_trees analysis contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "AnalysisInfo",
    "DependabilityAnalysisInfo",
    "FaultTreesInfo",
    "SafetyAnalysisInfo",
    "SafetyAnalysisProviderInfo",
    "SphinxSourcesInfo",
)
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "assumptions_of_use",
    "component_requirements",
    "dependability_analysis",
    "failure_modes",
    "fault_trees",
    "safety_analysis",
)
load("@trlc//:trlc.bzl", "trlc_specification")
load("//lib:analysis.bzl", "argv_of", "doc_dests", "expect_failure_message", "file_content", "file_write_json", "inputs_of", "lobster_levels", "lobster_sources", "outputs_of", "verdict_argv", "verdict_steps")

_ASSEMBLER = "Action"
_FM_SRC = Label("//:fixtures/aou_root_cause/failure_modes.trlc")
_API_DIAGRAM = Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")
_FTA_SRC = Label("//:fixtures/aou_root_cause/fta.puml")
_AOU_SRC = Label("//:fixtures/aou_root_cause/aou.trlc")
_COMP_REQ_SRC = Label("//:fixtures/comp_req_measure/comp_req.trlc")
_ASSESSMENTS_SRC = Label("//:fixtures/comp_req_measure/assessments.trlc")
_EXTRA_RSL = Label("//fixtures/spec_extras:extra_model.rsl")
_EXTRA_REQS = Label("//fixtures/spec_extras:project_requirements.trlc")

def _flag_values(argv, flag):
    """Values following `flag` up to the next `--` option."""
    if flag not in argv:
        return []
    values = []
    for arg in argv[argv.index(flag) + 1:]:
        if arg.startswith("--"):
            break
        values.append(arg)
    return values

def _basenames(paths):
    return [p.split("/")[-1] for p in paths]

def _assembler_flag(env, target, flag):
    return _basenames(_flag_values(argv_of(env, target, _ASSEMBLER, "safety_analysis.rst"), flag))

def _fixture_fault_trees(name):
    """failure_modes plus fault_trees over the shared AoU root-cause fixture."""
    util.helper_target(failure_modes, name = name + "_failure_modes", srcs = [_FM_SRC])
    util.helper_target(
        fault_trees,
        name = name + "_fault_trees",
        srcs = [_FTA_SRC],
        fta_package = "AouRootCauseFta",
        deps = [":" + name + "_failure_modes"],
    )
    return struct(failure_modes = ":" + name + "_failure_modes", fault_trees = ":" + name + "_fault_trees")

def _measure_deps_are_context_only_impl(env, target):
    env.expect.that_collection(_assembler_flag(env, target, "--safetymeasures")).contains_exactly(["comp_req.trlc"])
    env.expect.that_collection(_assembler_flag(env, target, "--assessments")).contains_exactly(["assessments.trlc"])
    env.expect.that_collection(_assembler_flag(env, target, "--dep-files")).contains_exactly(
        ["score_requirements_model.rsl", "aou.trlc"],
    )
    lobster_files = target[AnalysisInfo].lobster_files
    env.expect.that_collection(lobster_files.keys()).contains_exactly(
        ["fta_root_causes.lobster", "failuremodes.lobster", "assessments.lobster"],
    )
    assessments_lobster = target.label.name + ".lobster"
    env.expect.that_str(lobster_files["assessments.lobster"].basename).equals(assessments_lobster)

    # aou.trlc only resolves references: it is a dep file, not a --safetymeasures file.
    extraction_inputs = inputs_of(env, target, "Action", assessments_lobster)
    env.expect.that_collection(
        [f.basename for f in extraction_inputs if f.extension in ["trlc", "rsl"]],
    ).contains_exactly(
        ["assessments.trlc", "fta_events.trlc", "failure_modes.trlc", "comp_req.trlc", "aou.trlc", "score_requirements_model.rsl"],
    )
    env.expect.that_collection(target[SafetyAnalysisProviderInfo].aou_targets).contains_exactly([])

def _measure_deps_are_context_only_test(name):
    trees = _fixture_fault_trees(name)
    util.helper_target(assumptions_of_use, name = name + "_aous", srcs = [_AOU_SRC])
    util.helper_target(
        component_requirements,
        name = name + "_comp_req",
        srcs = [_COMP_REQ_SRC],
        deps = [":" + name + "_aous"],
    )
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        assessments = [_ASSESSMENTS_SRC],
        failure_modes = [trees.failure_modes],
        fault_trees = trees.fault_trees,
        safety_measures = [":" + name + "_comp_req"],
    )
    analysis_test(name = name, impl = _measure_deps_are_context_only_impl, target = ":" + name + "_sa")

def _measure_spec_is_merged_impl(env, target):
    env.expect.that_collection(_assembler_flag(env, target, "--safetymeasures")).contains_exactly(
        ["project_requirements.trlc"],
    )
    env.expect.that_collection(_assembler_flag(env, target, "--dep-files")).contains_exactly(
        ["score_requirements_model.rsl", "extra_model.rsl"],
    )

def _measure_spec_is_merged_test(name):
    trees = _fixture_fault_trees(name)
    util.helper_target(trlc_specification, name = name + "_extra_spec", srcs = [_EXTRA_RSL])
    util.helper_target(
        component_requirements,
        name = name + "_comp_req",
        srcs = [_EXTRA_REQS],
        spec = [":" + name + "_extra_spec"],
    )
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        failure_modes = [trees.failure_modes],
        fault_trees = trees.fault_trees,
        safety_measures = [":" + name + "_comp_req"],
    )
    analysis_test(name = name, impl = _measure_spec_is_merged_impl, target = ":" + name + "_sa")

def _fta_default_package_impl(env, target):
    expected = "{}__{}_fta".format(target.label.package.replace("/", "_"), target.label.name)
    env.expect.that_str(target[FaultTreesInfo].fta_package).equals(expected)
    env.expect.that_str(file_content(env, target, "fta_events.trlc")).equals("// no root cause diagrams\npackage {}\n".format(expected))
    env.expect.that_str(target[FaultTreesInfo].fault_trees.basename).equals("fault_trees.json")
    env.expect.that_str(file_content(env, target, "fault_trees.json")).equals('{"trees":[],"version":1}\n')

def _fta_default_package_test(name):
    util.helper_target(fault_trees, name = name + "_fault_trees")
    analysis_test(name = name, impl = _fta_default_package_impl, target = ":" + name + "_fault_trees")

def _srcs_helper(name):
    """safety_analysis parsing the shared diagram directly (no fault_trees target)."""
    util.helper_target(failure_modes, name = name + "_failure_modes", srcs = [_FM_SRC])
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        srcs = [_FTA_SRC],
        fta_package = "AouRootCauseFta",
        failure_modes = [":" + name + "_failure_modes"],
        assessments = [_ASSESSMENTS_SRC],
    )

def _srcs_impl(env, target):
    info = target[SafetyAnalysisInfo]
    env.expect.that_collection([f.basename for f in info.root_cause_lobster.to_list()]).contains_exactly(["fta_root_causes.lobster"])
    env.expect.that_collection([f.basename for f in info.failure_mode_lobster.to_list()]).contains_exactly([target.label.name.removesuffix("_sa") + "_failure_modes.lobster"])
    env.expect.that_collection([f.basename for f in info.assessment_lobster.to_list()]).contains_exactly([target.label.name + ".lobster"])
    env.expect.that_collection(_assembler_flag(env, target, "--fta-package")).contains_exactly(["AouRootCauseFta"])
    env.expect.that_collection(_assembler_flag(env, target, "--fault-trees")).contains_exactly(["fault_trees.json"])

    # The cli writes the diagrams' contents next to the trlc stub; the assembler needs it as input.
    fta_argv = argv_of(env, target, "Action", "fta_events.trlc")
    env.expect.that_collection(_basenames(_flag_values(fta_argv, "--fta-output-dir"))).contains_exactly([target.label.name])
    env.expect.that_collection(_basenames([f.path for f in inputs_of(env, target, _ASSEMBLER, "safety_analysis.rst")])).contains("fault_trees.json")

    # Defects only warn at build time; the safety_analysis test checks strictly.
    env.expect.that_collection(argv_of(env, target, "Action", "fta_events.trlc")).contains_none_of(["--fta-strict", "--fta-check"])

    # Findings name the workspace path of each diagram, and are an output group.
    fta_argv = argv_of(env, target, "Action", "fta_events.trlc")
    env.expect.that_collection(_basenames(_flag_values(fta_argv, "--source-name"))).contains_exactly(["fta.puml"])
    env.expect.that_collection(_flag_values(fta_argv, "--source-name")[0].split("/")).not_contains("bazel-out")
    env.expect.that_collection([f.basename for f in target[OutputGroupInfo].sarif.to_list()]).contains_exactly(
        ["fta_events.sarif", "fault_trees_render.sarif"],
    )
    env.expect.that_bool(file_write_json(env, target, "fault_trees.json")["warn_only"]).equals(False)

    config = file_write_json(env, target, "safety_analysis_check.json")
    env.expect.that_collection(config.keys()).contains_exactly(["failure_modes", "assessments", "measures", "fta_events"])
    env.expect.that_collection(_basenames(config["assessments"])).contains_exactly(["assessments.trlc"])
    env.expect.that_collection(_basenames(config["fta_events"])).contains_exactly(["fta_events.trlc"])

def _srcs_test(name):
    _srcs_helper(name)
    analysis_test(name = name, impl = _srcs_impl, target = ":" + name + "_sa")

def _fta_drawn_impl(env, target):
    actions = [action for action in target.actions if action.mnemonic == "DiagramRender"]
    env.expect.that_collection(actions).has_size(1)
    env.expect.that_collection(
        [file.basename for file in outputs_of(env, target, "DiagramRender", "fta.puml.score.svg")],
    ).contains("fta.puml.score.svg")

    # The SVG is of the copy the assembler writes with the links; findings name the authored diagram.
    spec = file_write_json(env, target, "fault_trees.json")["diagrams"][0]
    env.expect.that_str(spec["source"]).contains("/linked/fta.puml")
    env.expect.that_bool("/linked/" in spec["origin"]).equals(False)
    env.expect.that_str(spec["origin"]).contains("fta.puml")
    env.expect.that_collection(
        [file.basename for file in outputs_of(env, target, _ASSEMBLER, "safety_analysis.rst")],
    ).contains("fta.puml")
    inputs = inputs_of(env, target, "DiagramRender", "fta.puml.score.svg")
    env.expect.that_collection([file.basename for file in inputs]).contains_at_least(
        ["fta.puml", "fta_metamodel.puml"],
    )
    env.expect.that_collection(
        [file.basename for file in target[OutputGroupInfo].score_svg.to_list()],
    ).contains_exactly(["fta.puml.score.svg"])

    destinations = doc_dests(target[SphinxSourcesInfo])
    diagrams = [destination for destination in destinations if destination.endswith(".puml")]
    env.expect.that_collection(destinations).contains_at_least(
        [diagram + ".score.svg" for diagram in diagrams],
    )
    env.expect.that_collection(
        [file.basename for file in target[DefaultInfo].files.to_list() if file.basename.endswith(".score.svg")],
    ).contains_exactly([])

def _fta_drawn_test(name):
    _srcs_helper(name)
    analysis_test(name = name, impl = _fta_drawn_impl, target = ":" + name + "_sa")

def _fta_drawn_legacy_test(name):
    trees = _fixture_fault_trees(name)
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        failure_modes = [trees.failure_modes],
        fault_trees = trees.fault_trees,
    )
    analysis_test(name = name, impl = _fta_drawn_impl, target = ":" + name + "_sa")

def _srcs_default_package_impl(env, target):
    expected = "{}__{}_fta".format(target.label.package.replace("/", "_"), target.label.name)
    env.expect.that_collection(_assembler_flag(env, target, "--fta-package")).contains_exactly([expected])
    env.expect.that_collection(file_write_json(env, target, "safety_analysis_check.json")["fta_events"]).has_size(1)

def _srcs_default_package_test(name):
    util.helper_target(safety_analysis, name = name + "_sa", srcs = [_FTA_SRC])
    analysis_test(name = name, impl = _srcs_default_package_impl, target = ":" + name + "_sa")

def _measure_file_shared_impl(env, target):
    # A measure file that another list holds is still a measure of the analysis.
    env.expect.that_collection(_assembler_flag(env, target, "--safetymeasures")).contains_exactly([])
    config = file_write_json(env, target, "safety_analysis_check.json")
    env.expect.that_collection(_basenames(config["measures"])).contains_exactly(["assessments.trlc"])

def _measure_file_shared_test(name):
    util.helper_target(assumptions_of_use, name = name + "_measures", srcs = [_ASSESSMENTS_SRC])
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        srcs = [_FTA_SRC],
        assessments = [_ASSESSMENTS_SRC],
        safety_measures = [":" + name + "_measures"],
        tags = ["manual"],
    )
    analysis_test(name = name, impl = _measure_file_shared_impl, target = ":" + name + "_sa")

def _srcs_same_basename_impl(env, target):
    expect_failure_message(env, target, "srcs share the file name 'class_diagram.puml'")

def _srcs_same_basename_test(name):
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        srcs = [
            Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml"),
            Label("//lib:fixtures/unit_same_puml/unit_b/class_diagram.puml"),
        ],
        tags = ["manual"],
    )
    analysis_test(name = name, impl = _srcs_same_basename_impl, target = ":" + name + "_sa", expect_failure = True)

def _srcs_and_fault_trees_impl(env, target):
    expect_failure_message(env, target, "either srcs or fault_trees")

def _srcs_and_fault_trees_test(name):
    util.helper_target(fault_trees, name = name + "_fault_trees")
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        srcs = [_FTA_SRC],
        fta_package = "AouRootCauseFta",
        fault_trees = ":" + name + "_fault_trees",
        tags = ["manual"],
    )
    analysis_test(name = name, impl = _srcs_and_fault_trees_impl, target = ":" + name + "_sa", expect_failure = True)

def _sa_verdict_impl(env, target):
    env.expect.that_collection(verdict_steps(env, target).keys()).contains_exactly(["puml_cli", "trlc_check_runner", "lobster-ci-report"])
    fta_argv = verdict_argv(env, target, "puml_cli")
    env.expect.that_collection(fta_argv).contains("--fta-check")
    env.expect.that_collection(_basenames(_flag_values(fta_argv, "--file"))).contains_exactly(["fta.puml"])
    argv = verdict_argv(env, target, "trlc_check_runner")
    env.expect.that_collection(argv).contains_at_least(["--check", "trlc_checks.safety_analysis_check", "--check-config"])
    env.expect.that_str(argv[argv.index("--check-config") + 1].split("/")[-1]).equals("safety_analysis_check.json")
    env.expect.that_collection(argv).contains_none_of(["--warn-only"])

def _sa_verdict_test(name):
    _srcs_helper(name)
    analysis_test(name = name, impl = _sa_verdict_impl, target = ":" + name + "_sa")

def _sa_verdict_development_impl(env, target):
    env.expect.that_collection(verdict_argv(env, target, "trlc_check_runner")).contains("--warn-only")
    script = file_content(env, target, target.label.name + "_verdict_test")
    env.expect.that_str(script).contains("fault-tree diagram check failed (maturity=development)")
    env.expect.that_bool(file_write_json(env, target, "fault_trees.json")["warn_only"]).equals(True)

def _sa_verdict_development_test(name):
    util.helper_target(failure_modes, name = name + "_failure_modes", srcs = [_FM_SRC])
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        srcs = [_FTA_SRC],
        fta_package = "AouRootCauseFta",
        failure_modes = [":" + name + "_failure_modes"],
        maturity = "development",
    )
    analysis_test(name = name, impl = _sa_verdict_development_impl, target = ":" + name + "_sa")

def _sa_fault_trees_checked_impl(env, target):
    env.expect.that_collection(verdict_steps(env, target).keys()).contains_exactly(["puml_cli", "trlc_check_runner", "lobster-ci-report"])
    env.expect.that_collection(_basenames(_flag_values(verdict_argv(env, target, "puml_cli"), "--file"))).contains_exactly(["fta.puml"])

def _sa_fault_trees_checked_test(name):
    trees = _fixture_fault_trees(name)
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        failure_modes = [trees.failure_modes],
        fault_trees = trees.fault_trees,
    )
    analysis_test(name = name, impl = _sa_fault_trees_checked_impl, target = ":" + name + "_sa")

def _sa_report_impl(env, target):
    config = lobster_levels(env, target, "traceability_config.yaml")
    env.expect.that_str(config["Public API"]["kind"]).equals("requirements")
    env.expect.that_str(lobster_sources(config["Public API"])).contains(".lobster")
    env.expect.that_collection(config["Failure Modes"].get("trace-to", [])).contains_exactly(["Public API"])
    env.expect.that_collection(config["Root Causes"].get("trace-to", [])).contains_exactly(["Failure Modes"])
    env.expect.that_collection(config["Root Cause Assessments"].get("trace-to", [])).contains_exactly(["Root Causes"])

# The report starts at the public API of the designs the failure modes depend on.
def _sa_report_test(name):
    util.helper_target(
        architectural_design,
        name = name + "_design",
        public_api = [_API_DIAGRAM],
        package = "example_api",
    )
    util.helper_target(failure_modes, name = name + "_failure_modes", srcs = [_FM_SRC], deps = [":" + name + "_design"])
    util.helper_target(
        safety_analysis,
        name = name + "_sa",
        srcs = [_FTA_SRC],
        fta_package = "AouRootCauseFta",
        failure_modes = [":" + name + "_failure_modes"],
    )
    analysis_test(name = name, impl = _sa_report_impl, target = ":" + name + "_sa")

def _sa_report_without_api_impl(env, target):
    config = lobster_levels(env, target, "traceability_config.yaml")
    env.expect.that_bool("Public API" in config).equals(False)
    env.expect.that_bool("trace-to" in config["Failure Modes"]).equals(False)

def _sa_report_without_api_test(name):
    _srcs_helper(name)
    analysis_test(name = name, impl = _sa_report_without_api_impl, target = ":" + name + "_sa")

def _da_not_a_test_impl(env, target):
    env.expect.that_bool(target[DefaultInfo].files_to_run.executable == None).equals(True)
    env.expect.that_collection(target[DependabilityAnalysisInfo].lobster_files.keys()).contains_at_least(["failuremodes.lobster"])

def _da_not_a_test_test(name):
    _srcs_helper(name)
    util.helper_target(dependability_analysis, name = name + "_da", safety_analysis = [":" + name + "_sa"])
    analysis_test(name = name, impl = _da_not_a_test_impl, target = ":" + name + "_da")

def _da_deprecated_maturity_impl(env, target):
    env.expect.that_str(target[DependabilityAnalysisInfo].maturity).equals("development")
    env.expect.that_bool(target[DefaultInfo].files_to_run.executable == None).equals(True)

def _da_deprecated_maturity_test(name):
    _srcs_helper(name)
    util.helper_target(dependability_analysis, name = name + "_da", safety_analysis = [":" + name + "_sa"], maturity = "development")
    analysis_test(name = name, impl = _da_deprecated_maturity_impl, target = ":" + name + "_da")

def _legacy_analysis_impl(ctx):
    lobster = ctx.actions.declare_file(ctx.label.name + ".lobster")
    ctx.actions.write(lobster, "{}")
    return [
        DefaultInfo(files = depset([lobster])),
        AnalysisInfo(name = ctx.label.name, lobster_files = {"failuremodes.lobster": lobster}),
    ]

_legacy_analysis = rule(implementation = _legacy_analysis_impl)

def _da_legacy_analysis_impl(env, target):
    env.expect.that_collection(target[DependabilityAnalysisInfo].lobster_files.keys()).contains_exactly(["failuremodes.lobster"])

def _da_legacy_analysis_test(name):
    util.helper_target(_legacy_analysis, name = name + "_legacy")
    util.helper_target(dependability_analysis, name = name + "_da", safety_analysis = [":" + name + "_legacy"])
    analysis_test(name = name, impl = _da_legacy_analysis_impl, target = ":" + name + "_da")

def safety_analysis_test_suite(name):
    """Registers the safety_analysis analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _measure_deps_are_context_only_test,
            _measure_spec_is_merged_test,
            _fta_default_package_test,
            _srcs_test,
            _fta_drawn_test,
            _fta_drawn_legacy_test,
            _srcs_default_package_test,
            _measure_file_shared_test,
            _srcs_and_fault_trees_test,
            _srcs_same_basename_test,
            _sa_verdict_test,
            _sa_verdict_development_test,
            _sa_fault_trees_checked_test,
            _sa_report_test,
            _sa_report_without_api_test,
            _da_not_a_test_test,
            _da_deprecated_maturity_test,
            _da_legacy_analysis_test,
        ],
    )
