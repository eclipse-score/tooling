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
"""TL2 tests of the pages dependable_element generates (unit, component, section, software architecture)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "dependability_analysis",
    "dependable_element",
)

# buildifier: disable=bzl-visibility
load(
    "@score_tooling//bazel/rules/rules_score/private:de_docs.bzl",
    "render_assumed_system",
    "render_components",
    "render_section_page",
    "render_software_arch",
)

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:docs_layout.bzl", "doc_dir", "doc_path")

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:label_path.bzl", "label_path")
load("//lib:analysis.bzl", "file_content")
load(
    "//lib:fixtures.bzl",
    "fixture_asr",
    "fixture_component",
    "fixture_component_requirements",
    "fixture_dependable_element",
    "fixture_feature_requirements",
    "fixture_unit",
)

_DFA_SRC = Label(":docs_dfa.rst")
_DESIGN_SRC = Label("//lib:fixtures/design.puml")
_PUBLIC_API_SRC = Label("//:fixtures/clickable_example/public_api_detail.puml")
_CHECKLIST = "//analysis/dependable_element/same_name/pkg_a:dup"
_GLOSSARY = "//analysis/dependable_element/same_name/pkg_b:dup"

def _sibling(target, subject_suffix, fixture_name):
    """Label of the fixture `fixture_name` created next to the subject `<prefix><subject_suffix>`."""
    prefix = target.label.name[:-len(subject_suffix)]
    return target.label.same_package_label(prefix + fixture_name)

def _staged(target, section):
    prefix = "{}/{}/{}/".format(target.label.package, target.label.name, section)
    return sorted([
        f.short_path[len(prefix):]
        for f in target[DefaultInfo].files.to_list()
        if f.short_path.startswith(prefix)
    ])

# --- units and components ---------------------------------------------------

def _shared_component_impl(env, target):
    units = [_sibling(target, "_de_index", suffix) for suffix in ["_u", "_v"]]
    components = [_sibling(target, "_de_index", suffix) for suffix in ["_p1", "_p2", "_n"]]
    env.expect.that_collection(_staged(target, "units")).contains_exactly([label_path(u) + "/index.rst" for u in units])
    env.expect.that_collection(_staged(target, "components")).contains_exactly([
        label_path(component) + "/" + page + ".rst"
        for component, pages in zip(components, [["index", "subcomponents"], ["index", "subcomponents", "units"], ["index", "units"]])
        for page in pages
    ])
    env.expect.that_str(file_content(env, target, "components.rst")).equals(
        render_components([doc_path("component", c) for c in components[:2]]),
    )

# A nested component shared by two parents is staged once; the section page lists the top-level components.
def _shared_component_test(name):
    nested = fixture_component(name + "_n", components = [fixture_unit(name + "_u")])
    parent_1 = fixture_component(name + "_p1", components = [nested])
    parent_2 = fixture_component(name + "_p2", components = [fixture_unit(name + "_v"), nested])
    subject = fixture_dependable_element(name + "_de", components = [parent_1, parent_2])
    analysis_test(name = name, impl = _shared_component_impl, target = subject)

# --- software_arch page -----------------------------------------------------

def _software_arch(env, target):
    return file_content(env, target, "software_arch.rst")

def _expected_software_arch(feature_requirements = [], views = {}, analysis = []):
    by_view = {view: [] for view in ["static", "dynamic", "public_api", "internal_api"]}
    by_view.update(views)
    return render_software_arch(struct(
        feature_requirements = feature_requirements,
        architecture_by_view = by_view,
        architecture_other = [],
        dependability_analysis = analysis,
        design_names = {},
    ))["software_arch"]

def _dfa_entry(target):
    return doc_dir("dependability_analysis", _sibling(target, "_de_index", "_da")) + "/docs_dfa"

def _element(name, designs = [], requirements = [], components = [], analyses = []):
    """dependable_element `name` with the given inputs; returns the `<name>_index` label."""
    util.helper_target(
        dependable_element,
        name = name,
        architectural_design = designs,
        dependability_analysis = analyses,
        components = components,
        requirements = requirements,
        tests = [],
        integrity_level = "B",
    )
    return ":" + name + "_index"

def _software_arch_all_views_impl(env, target):
    design = doc_dir("architectural_design", _sibling(target, "_de_index", "_design"))
    feature = _sibling(target, "_de_index", "_feat")
    env.expect.that_str(_software_arch(env, target)).equals(_expected_software_arch(
        feature_requirements = [doc_path("feature_requirements", feature, feature.name)],
        views = {
            view: ["{}/{}/index".format(design, view)]
            for view in ["static", "dynamic", "public_api", "internal_api"]
        },
        analysis = [_dfa_entry(target)],
    ))

# Each view has its own entry in the fixed view order, followed by the dependability analysis.
def _software_arch_all_views_test(name):
    util.helper_target(
        architectural_design,
        name = name + "_design",
        package = "package_pub_api",
        static = [_DESIGN_SRC],
        dynamic = ["includes/main.puml"],
        public_api = [_PUBLIC_API_SRC],
        internal_api = [Label("//:fixtures/clickable_example/public_api_overview.puml")],
    )
    util.helper_target(dependability_analysis, name = name + "_da", dfa = [_DFA_SRC])
    asr = fixture_asr(name + "_asr")
    subject = _element(
        name + "_de",
        designs = [":" + name + "_design"],
        requirements = [fixture_feature_requirements(name + "_feat", deps = [asr])],
        analyses = [":" + name + "_da"],
    )
    analysis_test(name = name, impl = _software_arch_all_views_impl, target = subject)

def _software_arch_dependability_only_impl(env, target):
    env.expect.that_str(_software_arch(env, target)).equals(
        _expected_software_arch(analysis = [_dfa_entry(target)]),
    )

# Without design or feature requirements only the dependability analysis is listed.
def _software_arch_dependability_only_test(name):
    util.helper_target(dependability_analysis, name = name + "_da", dfa = [_DFA_SRC])
    subject = _element(name + "_de", analyses = [":" + name + "_da"])
    analysis_test(name = name, impl = _software_arch_dependability_only_impl, target = subject)

def _software_arch_absent_impl(env, target):
    env.expect.that_collection([f.basename for f in target[DefaultInfo].files.to_list()]).contains_none_of(["software_arch.rst"])
    env.expect.that_str(_index_page(env, target)).contains(".. toctree::\n   :hidden:\n\n   components\n   Traceability <traceability_report/index>\n")

# Without feature requirements, design or analysis there is no software architecture page.
def _software_arch_absent_test(name):
    subject = _element(name + "_de", components = [fixture_component(name + "_component")])
    analysis_test(name = name, impl = _software_arch_absent_impl, target = subject)

# --- section pages ----------------------------------------------------------

def _index_page(env, target):
    return file_content(env, target, target.label.name + "/index.rst")

def _section_pages_impl(env, target):
    asr = _sibling(target, "_de_index", "_asr")
    component_label = _sibling(target, "_de_index", "_component")
    for name, expected in [
        ("assumed_system", render_assumed_system(struct(
            assumed_system_requirements = [doc_path("assumed_system_requirements", asr, asr.name)],
            assumptions_of_use = [],
        ))),
        ("components", render_components([doc_path("component", component_label)])),
        ("checklists", render_section_page(
            "Checklists",
            ["glossary/_main/analysis/dependable_element/same_name/pkg_a/dup/content"],
            maxdepth = 2,
        )),
    ]:
        env.expect.that_str(file_content(env, target, name + ".rst")).equals(expected)
    env.expect.that_str(_index_page(env, target)).contains(
        ".. toctree::\n   :hidden:\n\n   assumed_system\n   components\n   Traceability <traceability_report/index>\n   checklists\n" +
        "   Glossary <glossary/_main/analysis/dependable_element/same_name/pkg_b/dup/content>\n",
    )
    env.expect.that_collection([f.basename for f in target[DefaultInfo].files.to_list()]).contains_none_of(["glossary.rst"])

# Each section page lists its entries; the index lists the non-empty sections in a fixed order.
def _section_pages_test(name):
    subject = fixture_dependable_element(
        name + "_de",
        requirements = [fixture_asr(name + "_asr")],
        components = [fixture_component(name + "_component")],
        checklists = [_CHECKLIST],
        glossary = [_GLOSSARY],
    )
    analysis_test(name = name, impl = _section_pages_impl, target = subject)

# --- verdict facade ---------------------------------------------------------

def _verdict_runfiles_impl(env, target):
    runfiles = [f.short_path for f in target[DefaultInfo].default_runfiles.files.to_list()]
    package_local = sorted([path for path in runfiles if not path.startswith("../")])
    index = "{}/{}_index/".format(target.label.package, target.label.name)
    env.expect.that_collection(package_local).contains_exactly([
        index + "architecture.json",
        index.rstrip("/") + "_report.json",
        index + "structural_findings.txt",
        index + "validation_inputs.json",
        "{}/{}_verdict_test".format(target.label.package, target.label.name),
        "lib/fixtures/asr.trlc",
        "lib/fixtures/comp_req_direct_asr.trlc",
    ])

# The verdict test depends on its evidence only, not on the generated documentation.
def _verdict_runfiles_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    fixture_dependable_element(
        name + "_de",
        requirements = [asr],
        components = [fixture_component(name + "_component", requirements = [comp_req], with_coverage_lock = True)],
    )
    analysis_test(name = name, impl = _verdict_runfiles_impl, target = ":" + name + "_de")

def dependable_element_pages_test_suite(name):
    """Registers the dependable_element generated-page analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _shared_component_test,
            _software_arch_all_views_test,
            _software_arch_dependability_only_test,
            _software_arch_absent_test,
            _section_pages_test,
            _verdict_runfiles_test,
        ],
    )
