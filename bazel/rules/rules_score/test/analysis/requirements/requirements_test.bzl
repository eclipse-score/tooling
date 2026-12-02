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
"""TL2 tests of the requirements macros' analysis contract (rules_testing).

Covers assumed_system_requirements, feature_requirements, component_requirements
and assumptions_of_use.
"""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "AssumedSystemRequirementsInfo",
    "AssumptionsOfUseInfo",
    "ComponentRequirementsInfo",
    "FeatureRequirementsInfo",
    "SphinxSourcesInfo",
)
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "assumed_system_requirements",
    "assumptions_of_use",
    "component_requirements",
    "feature_requirements",
    "rst_to_trlc",
)
load("@trlc//:trlc.bzl", "TrlcProviderInfo", "trlc_specification")
load("//lib:analysis.bzl", "argv_of", "flag_value", "output_path")

_RST = {
    "aou": Label("//:fixtures/rst_requirements/assumptions_of_use.rst"),
    "asr": Label("//:fixtures/rst_requirements/assumed_system_requirements.rst"),
    "comp": Label("//:fixtures/rst_requirements/component_requirements.rst"),
    "feat": Label("//:fixtures/rst_requirements/feature_requirements.rst"),
}
_TRLC = {
    "asr": Label("//:fixtures/multi_spec/assumed_system_requirements.trlc"),
    "comp": Label("//:fixtures/multi_spec/component_requirements.trlc"),
    "feat": Label("//:fixtures/multi_spec/feature_requirements.trlc"),
}
_EXTRA_RSL = Label("//fixtures/spec_extras:extra_model.rsl")
_SCORE_RSL = "score_requirements_model.rsl"

def _basenames(files):
    return [f.basename for f in files.to_list()]

def _short_paths(files):
    return [f.short_path for f in files.to_list()]

def _sibling(target, subject_suffix, fixture_suffix):
    """Label of the fixture `<prefix><fixture_suffix>` next to the subject `<prefix><subject_suffix>`."""
    prefix = target.label.name[:-len(subject_suffix)]
    return target.label.same_package_label(prefix + fixture_suffix)

def _converted(label, stem):
    """short_path of the single .trlc file converted by the rst_to_trlc target `label`."""
    return "{}/{}/0/{}.trlc".format(label.package, label.name, stem)

def _rendered(label):
    return "{}/{}.rst".format(label.package, label.name)

def _rst_fixture(name, macro, kind, ref_package = "", deps = []):
    """`macro` target `name` with srcs converted from the shared `kind` RST file by `<name>_trlc`."""
    util.helper_target(
        rst_to_trlc,
        name = name + "_trlc",
        srcs = [_RST[kind]],
        ref_package = ref_package,
    )
    util.helper_target(macro, name = name, srcs = [":" + name + "_trlc"], deps = deps)
    return ":" + name

def _expect_trlc_info(env, target, reqs, deps):
    info = target[TrlcProviderInfo]
    env.expect.that_collection(_short_paths(info.reqs)).contains_exactly(reqs)
    env.expect.that_collection(_short_paths(info.deps)).contains_exactly(deps)
    env.expect.that_collection(_basenames(info.spec)).contains_exactly([_SCORE_RSL])
    env.expect.that_collection(_short_paths(target[DefaultInfo].files)).contains_exactly(
        reqs + deps + _short_paths(info.spec),
    )

def _expect_sphinx(env, target, deps):
    info = target[SphinxSourcesInfo]
    own = _rendered(target.label)
    env.expect.that_collection(_short_paths(info.srcs)).contains_exactly([own])
    env.expect.that_collection(_short_paths(info.deps)).contains_exactly([own] + [_rendered(d) for d in deps])
    env.expect.that_collection(_short_paths(info.aux_srcs)).contains_exactly([])

def _expect_render(env, target, title, dep_basenames):
    """Asserts the TrlcToRst argv: own sources are rendered, spec and deps are parse-only."""
    argv = argv_of(env, target, "TrlcToRst", target.label.name + ".rst")
    env.expect.that_str(flag_value(argv, "--title")).equals(title)
    env.expect.that_str(flag_value(argv, "--output")).equals(
        output_path(env, target, "TrlcToRst", target.label.name + ".rst"),
    )
    if "--source-files" not in argv or "--dep-files" not in argv:
        env.fail("TrlcToRst argv lacks --source-files or --dep-files: {}".format(argv))
        return
    source_files = argv[argv.index("--source-files") + 1:argv.index("--dep-files")]
    dep_files = argv[argv.index("--dep-files") + 1:]
    env.expect.that_collection(source_files).contains_exactly(
        [f.path for f in target[TrlcProviderInfo].reqs.to_list()],
    )
    env.expect.that_collection([p.split("/")[-1] for p in dep_files]).contains_exactly(dep_basenames)

def _expect_lobster(env, target, config_basename):
    lobster = target.label.name + ".lobster"
    argv = argv_of(env, target, "Action", lobster)
    env.expect.that_str((flag_value(argv, "--config") or "").split("/")[-1]).equals(config_basename)
    env.expect.that_str(flag_value(argv, "--out")).equals(output_path(env, target, "Action", lobster))

# ============================================================================
# One test per requirements kind, fed with rst_to_trlc output
# ============================================================================

def _asr_from_rst_impl(env, target):
    converter = _sibling(target, "_asr", "_asr_trlc")
    info = target[AssumedSystemRequirementsInfo]
    env.expect.that_str(info.name).equals(target.label.name)
    env.expect.that_collection(_basenames(info.srcs)).contains_exactly([target.label.name + ".lobster"])
    _expect_trlc_info(env, target, reqs = [_converted(converter, "assumed_system_requirements")], deps = [])
    _expect_sphinx(env, target, deps = [])
    _expect_render(env, target, "Assumed System Requirements", [_SCORE_RSL])
    _expect_lobster(env, target, "lobster_assumed_system_req.yaml")

def _asr_from_rst_test(name):
    subject = _rst_fixture(name + "_asr", assumed_system_requirements, "asr")
    analysis_test(name = name, impl = _asr_from_rst_impl, target = subject)

def _feat_from_rst_impl(env, target):
    asr = _sibling(target, "_feat", "_asr")
    asr_trlc = _converted(_sibling(target, "_feat", "_asr_trlc"), "assumed_system_requirements")
    info = target[FeatureRequirementsInfo]
    env.expect.that_str(info.name).equals(target.label.name)
    env.expect.that_collection(_basenames(info.srcs)).contains_exactly([target.label.name + ".lobster"])
    env.expect.that_collection(_basenames(info.assumed_system_srcs)).contains_exactly([asr.name + ".lobster"])
    _expect_trlc_info(
        env,
        target,
        reqs = [_converted(_sibling(target, "_feat", "_feat_trlc"), "feature_requirements")],
        deps = [asr_trlc],
    )
    _expect_sphinx(env, target, deps = [asr])
    _expect_render(env, target, "Feature Requirements", [_SCORE_RSL, "assumed_system_requirements.trlc"])
    _expect_lobster(env, target, "lobster_feat_req.yaml")

def _feat_from_rst_test(name):
    asr = _rst_fixture(name + "_asr", assumed_system_requirements, "asr")
    subject = _rst_fixture(
        name + "_feat",
        feature_requirements,
        "feat",
        ref_package = "AssumedSystemRequirements",
        deps = [asr],
    )
    analysis_test(name = name, impl = _feat_from_rst_impl, target = subject)

def _comp_from_rst_impl(env, target):
    asr = _sibling(target, "_comp", "_asr")
    feat = _sibling(target, "_comp", "_feat")
    info = target[ComponentRequirementsInfo]
    env.expect.that_str(info.name).equals(target.label.name)
    env.expect.that_collection(_basenames(info.srcs)).contains_exactly([target.label.name + ".lobster"])
    _expect_trlc_info(
        env,
        target,
        reqs = [_converted(_sibling(target, "_comp", "_comp_trlc"), "component_requirements")],
        deps = [
            _converted(_sibling(target, "_comp", "_asr_trlc"), "assumed_system_requirements"),
            _converted(_sibling(target, "_comp", "_feat_trlc"), "feature_requirements"),
        ],
    )
    _expect_sphinx(env, target, deps = [asr, feat])
    _expect_render(
        env,
        target,
        "Component Requirements",
        [_SCORE_RSL, "assumed_system_requirements.trlc", "feature_requirements.trlc"],
    )
    _expect_lobster(env, target, "lobster_comp_req.yaml")

def _comp_from_rst_test(name):
    asr = _rst_fixture(name + "_asr", assumed_system_requirements, "asr")
    feat = _rst_fixture(
        name + "_feat",
        feature_requirements,
        "feat",
        ref_package = "AssumedSystemRequirements",
        deps = [asr],
    )
    subject = _rst_fixture(
        name + "_comp",
        component_requirements,
        "comp",
        ref_package = "FeatureRequirements",
        deps = [asr, feat],
    )
    analysis_test(name = name, impl = _comp_from_rst_impl, target = subject)

def _aou_from_rst_impl(env, target):
    converter = _sibling(target, "_aou", "_aou_trlc")
    info = target[AssumptionsOfUseInfo]
    env.expect.that_str(info.name).equals(target.label.name)
    env.expect.that_collection(_basenames(info.aou_lobster)).contains_exactly([target.label.name + ".lobster"])
    _expect_trlc_info(env, target, reqs = [_converted(converter, "assumptions_of_use")], deps = [])
    _expect_sphinx(env, target, deps = [])
    _expect_render(env, target, "Assumptions of Use", [_SCORE_RSL])
    _expect_lobster(env, target, "lobster_aou.yaml")

def _aou_from_rst_test(name):
    subject = _rst_fixture(name + "_aou", assumptions_of_use, "aou")
    analysis_test(name = name, impl = _aou_from_rst_impl, target = subject)

# ============================================================================
# srcs routing
# ============================================================================

def _provider_srcs_routed_to_deps_impl(env, target):
    asr = _sibling(target, "_feat", "_asr")
    _expect_trlc_info(
        env,
        target,
        reqs = [_converted(_sibling(target, "_feat", "_feat_trlc"), "feature_requirements")],
        deps = [_converted(_sibling(target, "_feat", "_asr_trlc"), "assumed_system_requirements")],
    )
    env.expect.that_collection(
        _basenames(target[FeatureRequirementsInfo].assumed_system_srcs),
    ).contains_exactly([asr.name + ".lobster"])
    _expect_sphinx(env, target, deps = [asr])

def _provider_srcs_routed_to_deps_test(name):
    asr = _rst_fixture(name + "_asr", assumed_system_requirements, "asr")
    util.helper_target(
        rst_to_trlc,
        name = name + "_feat_trlc",
        srcs = [_RST["feat"]],
        ref_package = "AssumedSystemRequirements",
    )
    util.helper_target(
        feature_requirements,
        name = name + "_feat",
        srcs = [asr, ":" + name + "_feat_trlc"],
    )
    analysis_test(name = name, impl = _provider_srcs_routed_to_deps_impl, target = name + "_feat")

# ============================================================================
# image_srcs
# ============================================================================

def _image_srcs_impl(env, target):
    package = target.label.package
    env.expect.that_collection(_short_paths(target[SphinxSourcesInfo].srcs)).contains_exactly([
        _rendered(target.label),
        package + "/diagrams/arch.png",
        package + "/diagrams/arch.svg",
    ])

def _image_srcs_test(name):
    util.helper_target(
        feature_requirements,
        name = name + "_feat",
        srcs = [_TRLC["feat"]],
        image_srcs = ["diagrams/arch.svg", "diagrams/arch.png"],
    )
    analysis_test(name = name, impl = _image_srcs_impl, target = name + "_feat")

# ============================================================================
# spec: extra specifications are merged on top of the S-CORE model
# ============================================================================

def _extra_spec(name):
    util.helper_target(trlc_specification, name = name, srcs = [_EXTRA_RSL])
    return ":" + name

def _expect_extra_spec(env, target):
    env.expect.that_collection(_basenames(target[TrlcProviderInfo].spec)).contains_exactly(
        [_SCORE_RSL, "extra_model.rsl"],
    )

def _spec_list_impl(env, target):
    _expect_extra_spec(env, target)
    argv = argv_of(env, target, "TrlcToRst", target.label.name + ".rst")
    env.expect.that_collection(argv).contains_at_least([f.path for f in target[TrlcProviderInfo].spec.to_list()])

def _spec_list_test(name, macro, kind):
    util.helper_target(macro, name = name + "_subject", srcs = [_TRLC[kind]], spec = [_extra_spec(name + "_spec")])
    analysis_test(name = name, impl = _spec_list_impl, target = name + "_subject")

def _asr_spec_list_test(name):
    _spec_list_test(name, assumed_system_requirements, "asr")

def _feat_spec_list_test(name):
    _spec_list_test(name, feature_requirements, "feat")

def _comp_spec_list_test(name):
    _spec_list_test(name, component_requirements, "comp")

def _spec_single_label_impl(env, target):
    _expect_extra_spec(env, target)

def _spec_single_label_test(name):
    util.helper_target(
        component_requirements,
        name = name + "_subject",
        srcs = [_TRLC["comp"]],
        spec = _extra_spec(name + "_spec"),
    )
    analysis_test(name = name, impl = _spec_single_label_impl, target = name + "_subject")

def _spec_inherited_from_deps_impl(env, target):
    _expect_extra_spec(env, target)

def _spec_inherited_from_deps_test(name):
    util.helper_target(
        assumed_system_requirements,
        name = name + "_asr",
        srcs = [_TRLC["asr"]],
        spec = [_extra_spec(name + "_spec")],
    )
    util.helper_target(
        feature_requirements,
        name = name + "_feat",
        srcs = [_TRLC["feat"]],
        deps = [":" + name + "_asr"],
    )
    analysis_test(name = name, impl = _spec_inherited_from_deps_impl, target = name + "_feat")

def requirements_test_suite(name):
    """Registers the requirements macros' analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _asr_from_rst_test,
            _feat_from_rst_test,
            _comp_from_rst_test,
            _aou_from_rst_test,
            _provider_srcs_routed_to_deps_test,
            _image_srcs_test,
            _asr_spec_list_test,
            _feat_spec_list_test,
            _comp_spec_list_test,
            _spec_single_label_test,
            _spec_inherited_from_deps_test,
        ],
    )
