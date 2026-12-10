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

load("@rules_cc//cc:defs.bzl", "cc_library", "cc_test")
load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "dependability_analysis",
    "dependable_element",
    "unit",
    "unit_design",
)

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:label_path.bzl", "label_display", "label_path")
load("//lib:analysis.bzl", "file_content", "template_substitutions")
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
_DFA_SRC = Label(":docs_dfa.rst")
_DESIGN_SRC = Label("//lib:fixtures/design.puml")
_UNIT_DESIGN_RST = Label("//lib:fixtures/unit_same_puml/unit_a/design.rst")
_UNIT_DESIGN_PUML = Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")
_PUBLIC_API_SRC = Label("//:fixtures/clickable_example/public_api_detail.puml")
_CHECKLIST = "//analysis/dependable_element/same_name/pkg_a:dup"
_GLOSSARY = "//analysis/dependable_element/same_name/pkg_b:dup"

def _sibling(target, subject_suffix, fixture_name):
    """Label of the fixture `fixture_name` created next to the subject `<prefix><subject_suffix>`."""
    prefix = target.label.name[:-len(subject_suffix)]
    return target.label.same_package_label(prefix + fixture_name)

def _page(env, target, section, label):
    return file_content(env, target, "{}/{}/index.rst".format(section, label_path(label)))

def _toctree(entries, maxdepth = 1):
    return ".. toctree::\n   :maxdepth: {}\n\n   {}\n".format(maxdepth, "\n   ".join(entries))

def _staged(target, section):
    prefix = "{}/{}/{}/".format(target.label.package, target.label.name, section)
    return sorted([
        f.short_path[len(prefix):]
        for f in target[DefaultInfo].files.to_list()
        if f.short_path.startswith(prefix)
    ])

# --- unit page --------------------------------------------------------------

def _unit_page_impl(env, target):
    unit_label = _sibling(target, "_de_index", "_unit")
    implementation = _sibling(target, "_de_index", "_impl")
    title = "``{}``".format(label_display(unit_label))
    page = _page(env, target, "units", unit_label)
    head, separator, tests = page.partition("Tests\n-----\n")
    env.expect.that_str(head).equals(
        "\n\n{title}\n{underline}\n\n".format(title = title, underline = "=" * len(title)) +
        "\nUnit Design\n-----------\n\n.. include:: design.rst.inc\n\n\n" +
        "Implementation\n--------------\n\nThis unit is implemented by the following targets:\n\n" +
        "- ``{}``\n\n".format(label_display(implementation)),
    )
    env.expect.that_str(separator).equals("Tests\n-----\n")
    env.expect.that_str(tests).contains("\nThis unit is verified by the following test targets:\n\n- ``")
    env.expect.that_str(tests).contains("_test_test_gtest_report_test.xml``\n")

# A unit page lists the unit design fragments, implementation targets and tests, in that order.
def _unit_page_test(name):
    util.helper_target(cc_library, name = name + "_impl")
    util.helper_target(cc_test, name = name + "_test", srcs = [_TEST_SRC])
    util.helper_target(unit_design, name = name + "_design", static = [_UNIT_DESIGN_PUML, _UNIT_DESIGN_RST])
    util.helper_target(
        unit,
        name = name + "_unit",
        unit_design = [":" + name + "_design"],
        implementation = [":" + name + "_impl"],
        tests = [":" + name + "_test"],
    )
    subject = fixture_dependable_element(
        name + "_de",
        components = [fixture_component(name + "_component", components = [":" + name + "_unit"])],
    )
    analysis_test(name = name, impl = _unit_page_impl, target = subject)

# --- component page ---------------------------------------------------------

def _component_page_impl(env, target):
    component_label = _sibling(target, "_de_index", "_parent")
    nested = _sibling(target, "_de_index", "_nested")
    unit_a = _sibling(target, "_de_index", "_unit_a")
    unit_b = _sibling(target, "_de_index", "_unit_b")
    page = _page(env, target, "components", component_label)
    title = "``{}``".format(label_display(component_label))
    to_srcdir = "../" * (label_path(component_label).count("/") + 2)

    env.expect.that_str(page).contains("\n\n{}\n{}\n\n".format(title, "=" * len(title)))
    env.expect.that_str(page).contains("Component Requirements\n----------------------\n\n.. toctree::\n   :maxdepth: 2\n\n   requirements/")
    env.expect.that_str(page).contains("Units\n-----\n\n" + _toctree(
        [to_srcdir + "units/" + label_path(label) + "/index" for label in [unit_a, unit_b]],
        maxdepth = 3,
    ))
    env.expect.that_bool(label_path(nested) in page).equals(False)

# A component page lists its requirements and the units of its whole subtree, as relative references.
def _component_page_test(name):
    asr = fixture_asr(name + "_asr")
    comp_req = fixture_component_requirements(name + "_comp_req", deps = [asr])
    nested = fixture_component(name + "_nested", components = [fixture_unit(name + "_unit_b")])
    parent = fixture_component(
        name + "_parent",
        requirements = [comp_req],
        components = [fixture_unit(name + "_unit_a"), nested],
    )
    subject = fixture_dependable_element(name + "_de", requirements = [asr], components = [parent])
    analysis_test(name = name, impl = _component_page_impl, target = subject)

def _shared_component_impl(env, target):
    unit_u = _sibling(target, "_de_index", "_u")
    unit_v = _sibling(target, "_de_index", "_v")
    env.expect.that_collection(_staged(target, "units")).contains_exactly([
        label_path(unit_u) + "/index.rst",
        label_path(unit_v) + "/index.rst",
    ])
    env.expect.that_collection(_staged(target, "components")).contains_exactly([
        label_path(_sibling(target, "_de_index", "_p1")) + "/index.rst",
        label_path(_sibling(target, "_de_index", "_p2")) + "/index.rst",
    ])
    for parent, expected in [("_p1", [unit_u]), ("_p2", [unit_v, unit_u])]:
        parent_label = _sibling(target, "_de_index", parent)
        to_srcdir = "../" * (label_path(parent_label).count("/") + 2)
        env.expect.that_str(_page(env, target, "components", parent_label)).contains(
            "Units\n-----\n\n" + _toctree(
                [to_srcdir + "units/" + label_path(label) + "/index" for label in expected],
                maxdepth = 3,
            ),
        )

# A nested component shared by two parents yields one unit page; each parent lists the units in declaration order.
def _shared_component_test(name):
    nested = fixture_component(name + "_n", components = [fixture_unit(name + "_u")])
    parent_1 = fixture_component(name + "_p1", components = [nested])
    parent_2 = fixture_component(name + "_p2", components = [fixture_unit(name + "_v"), nested])
    subject = fixture_dependable_element(name + "_de", components = [parent_1, parent_2])
    analysis_test(name = name, impl = _shared_component_impl, target = subject)

# --- software_arch page -----------------------------------------------------

def _heading(title, char):
    return "{}\n{}\n\n".format(title, char * len(title))

def _software_arch(env, target):
    return file_content(env, target, "software_arch.rst")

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
    design = label_path(_sibling(target, "_de_index", "_design"))
    feature = _sibling(target, "_de_index", "_feat")
    dfa = "dependability_analysis/{}/docs_dfa".format(label_path(_sibling(target, "_de_index", "_da")))
    views = [("Static Design", "static"), ("Dynamic Design", "dynamic"), ("Public API", "public_api"), ("Internal API", "internal_api")]
    blocks = [
        _heading("Software Architectural Level", "-") + _toctree(
            ["feature_requirements/{}/{}".format(label_path(feature), feature.name)],
        ),
    ]
    for title, view in views:
        blocks.append(_heading(title, "~") + _toctree(["architectural_design/{}/{}/index".format(design, view)]))
    blocks.append(_heading("Dependability Analysis", "~") + _toctree([dfa]))
    env.expect.that_str(_software_arch(env, target)).equals("\n".join(blocks))

# Each view has its own subsection in the fixed view order, followed by the dependability analysis.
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
    dfa = "dependability_analysis/{}/docs_dfa".format(label_path(_sibling(target, "_de_index", "_da")))
    env.expect.that_str(_software_arch(env, target)).equals(
        _heading("Software Architectural Level", "-") + _toctree([dfa]),
    )

# Without design or feature requirements the dependability analysis is listed without subsections.
def _software_arch_dependability_only_test(name):
    util.helper_target(dependability_analysis, name = name + "_da", dfa = [_DFA_SRC])
    subject = _element(name + "_de", analyses = [":" + name + "_da"])
    analysis_test(name = name, impl = _software_arch_dependability_only_impl, target = subject)

def _software_arch_absent_impl(env, target):
    env.expect.that_collection([f.basename for f in target[DefaultInfo].files.to_list()]).contains_none_of(["software_arch.rst"])
    env.expect.that_str(template_substitutions(env, target, "index.rst")["{sections}"]).equals("components\n   traceability")

# Without feature requirements, design or analysis there is no software architecture page.
def _software_arch_absent_test(name):
    subject = _element(name + "_de", components = [fixture_component(name + "_component")])
    analysis_test(name = name, impl = _software_arch_absent_impl, target = subject)

# --- section pages ----------------------------------------------------------

def _section_pages_impl(env, target):
    asr = _sibling(target, "_de_index", "_asr")
    component_label = _sibling(target, "_de_index", "_component")
    page = lambda name: template_substitutions(env, target, name + ".rst")
    env.expect.that_dict(page("assumed_system")).contains_exactly({
        "{title}": "Assumed System",
        "{underline}": "-" * len("Assumed System"),
        "{maxdepth}": "1",
        "{entries}": "assumed_system_requirements/{}/{}".format(label_path(asr), asr.name),
    })
    env.expect.that_dict(page("components")).contains_exactly({
        "{title}": "Components",
        "{underline}": "-" * len("Components"),
        "{maxdepth}": "1",
        "{entries}": "components/{}/index".format(label_path(component_label)),
    })
    env.expect.that_dict(page("checklists")).contains_exactly({
        "{title}": "Checklists",
        "{underline}": "-" * len("Checklists"),
        "{maxdepth}": "2",
        "{entries}": "checklists/_main/analysis/dependable_element/same_name/pkg_a/dup/content",
    })
    env.expect.that_dict(page("glossary")).contains_exactly({
        "{title}": "Glossary",
        "{underline}": "-" * len("Glossary"),
        "{maxdepth}": "2",
        "{entries}": "glossary/_main/analysis/dependable_element/same_name/pkg_b/dup/content",
    })
    env.expect.that_dict(template_substitutions(env, target, "index.rst")).contains_at_least({
        "{sections}": "assumed_system\n   components\n   traceability\n   checklists\n   glossary",
    })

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
        index + "de_verdict_traceability_report.json",
        index + "structural_findings.txt",
        index + "test_case_coverage/_main/{}/{}_component.lobster".format(
            target.label.package,
            target.label.name.removesuffix("_de"),
        ),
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
            _unit_page_test,
            _component_page_test,
            _shared_component_test,
            _software_arch_all_views_test,
            _software_arch_dependability_only_test,
            _software_arch_absent_test,
            _section_pages_test,
            _verdict_runfiles_test,
        ],
    )
