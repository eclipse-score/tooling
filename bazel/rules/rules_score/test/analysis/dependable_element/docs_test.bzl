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
"""TL2 tests of the dependable_element documentation output (index, sphinx_module, serve, needs)."""

# buildifier: disable=bzl-visibility
load("@rules_python//sphinxdocs/private:sphinx_docs_library_info.bzl", "SphinxDocsLibraryInfo")
load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load(
    "@score_tooling//bazel/rules/rules_score:providers.bzl",
    "CertifiedScope",
    "DependableElementInfo",
    "DependableElementLobsterInfo",
    "ForwardedAoUInfo",
    "SphinxIndexFileInfo",
    "SphinxModuleInfo",
    "SphinxNeedsInfo",
)
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "dependability_analysis", "dependable_element")
load("@tooling_provenance//:provenance.bzl", "TOOLING_VERSION")
load("//lib:analysis.bzl", "find_action", "flag_value", "inputs_of", "template_substitutions")
load(
    "//lib:fixtures.bzl",
    "fixture_asr",
    "fixture_component",
    "fixture_feature_requirements",
    "fixture_unit",
)

_DFA_SRC = Label(":docs_dfa.rst")
_HTML_BUILD = "SphinxHtmlBuild"

def _docs_element(name, deps = [], **kwargs):
    """dependable_element `name` with a DFA, feature requirements and one component with one unit."""
    util.helper_target(dependability_analysis, name = name + "_da", dfa = [_DFA_SRC])
    asr = fixture_asr(name + "_asr")
    unit = fixture_unit(name + "_unit")
    util.helper_target(
        dependable_element,
        name = name,
        architectural_design = [],
        dependability_analysis = [":" + name + "_da"],
        components = [fixture_component(name + "_component", components = [unit])],
        requirements = [fixture_feature_requirements(name + "_feat", deps = [asr])],
        tests = [],
        deps = deps,
        integrity_level = "B",
        **kwargs
    )
    return ":" + name

def _element_name(target, suffix):
    return target.label.name.removesuffix(suffix)

def _short_paths(files):
    return sorted([f.short_path for f in files])

# --- <name>_index ------------------------------------------------------------

def _docs_index_outputs_impl(env, target):
    pkg = target.label.package
    element = _element_name(target, "_index")
    root = "{}/{}/".format(pkg, target.label.name)
    staged = "/_main/{}/{}_".format(pkg, element)
    env.expect.that_collection(_short_paths(target[DefaultInfo].files.to_list())).contains_exactly([
        root + "architecture.json",
        root + "components.rst",
        root + "components" + staged + "component/index.rst",
        root + "de_traceability_config",
        root + "dependability_analysis" + staged + "da/docs_dfa.rst",
        root + "diagram_links.json",
        root + "feature_requirements" + staged + "feat/{}_feat.rst".format(element),
        root + "index.rst",
        root + "software_arch.rst",
        root + "traceability.rst",
        root + "traceability_report",
        root + "units" + staged + "unit/index.rst",
        "{}/{}_report.json".format(pkg, target.label.name),
    ])

def _docs_index_outputs_test(name):
    _docs_element(name + "_de")
    analysis_test(name = name, impl = _docs_index_outputs_impl, target = ":" + name + "_de_index")

def _docs_index_file_impl(env, target):
    index_file = target[SphinxIndexFileInfo].index_file
    env.expect.that_str(index_file.short_path).equals(
        "{}/{}/index.rst".format(target.label.package, target.label.name),
    )
    substitutions = template_substitutions(env, target, "index.rst")
    element = _element_name(target, "_index")
    dep = target.label.same_package_label(element.removesuffix("_de") + "_dep")
    env.expect.that_dict(substitutions).contains_exactly({
        "{title}": element,
        "{underline}": "=" * len(element),
        "{sections}": "software_arch\n   components\n   traceability",
        "{submodules}": "* `//{0}:{1} <_main/{0}/{1}_doc/index.html>`_".format(dep.package, dep.name),
        "{tooling_version}": TOOLING_VERSION,
    })

def _docs_index_file_test(name):
    _docs_element(name + "_dep")
    _docs_element(name + "_de", deps = [":" + name + "_dep"])
    analysis_test(name = name, impl = _docs_index_file_impl, target = ":" + name + "_de_index")

# --- <name>_doc --------------------------------------------------------------

def _docs_sphinx_entry_point_impl(env, target):
    element = _element_name(target, "_doc")
    action = find_action(env, target, _HTML_BUILD, "_html")
    if action == None:
        return
    html_dir = [o for o in action.outputs.to_list() if o.basename == "_html"][0].path
    env.expect.that_collection(action.argv[1:3]).contains_exactly([
        html_dir.removesuffix("_html") + element + "_index",
        html_dir,
    ]).in_order()

def _docs_sphinx_entry_point_test(name):
    _docs_element(name + "_de")
    analysis_test(name = name, impl = _docs_sphinx_entry_point_impl, target = ":" + name + "_de_doc")

def _docs_all_sources_relocated_impl(env, targets):
    doc = targets.doc
    pkg = doc.label.package
    relocated_root = "{}/{}/".format(pkg, doc.label.name)
    expected = [
        relocated_root + f.short_path.removeprefix(pkg + "/")
        for f in targets.index[DefaultInfo].files.to_list()
    ]
    inputs = inputs_of(env, doc, _HTML_BUILD, "_html")
    relocated = [
        f.short_path
        for f in inputs
        if f.short_path.startswith(relocated_root) and f.basename not in ["conf.py", "needs_external_needs.json"]
    ]
    env.expect.that_collection(relocated).contains("{}{}_index/index.rst".format(relocated_root, _element_name(doc, "_doc")))
    env.expect.that_collection(relocated).contains_exactly(expected)

def _docs_all_sources_relocated_test(name):
    _docs_element(name + "_de")
    analysis_test(
        name = name,
        impl = _docs_all_sources_relocated_impl,
        targets = {"doc": ":" + name + "_de_doc", "index": ":" + name + "_de_index"},
    )

def _worker_gating_impl(env, target, worker_enabled):
    action = find_action(env, target, _HTML_BUILD, "_html")
    if action == None:
        return
    argv = action.argv
    html_dir = [o for o in action.outputs.to_list() if o.basename == "_html"][0].path
    if worker_enabled:
        env.expect.that_collection(argv).contains_none_of(["--jobs"])
    else:
        env.expect.that_str(flag_value(argv, "--jobs")).equals("auto")
    env.expect.that_str(flag_value(argv, "--doctree-dir")).equals(html_dir + "_html_doctrees")

def _docs_worker_gating_enabled_impl(env, target):
    _worker_gating_impl(env, target, True)

def _docs_worker_gating_enabled_test(name):
    _docs_element(name + "_de", allow_persistent_workers = True)
    analysis_test(name = name, impl = _docs_worker_gating_enabled_impl, target = ":" + name + "_de_doc")

def _docs_worker_gating_disabled_impl(env, target):
    _worker_gating_impl(env, target, False)

def _docs_worker_gating_disabled_test(name):
    _docs_element(name + "_de")
    analysis_test(name = name, impl = _docs_worker_gating_disabled_impl, target = ":" + name + "_de_doc")

# --- <name>, <name>.serve, <name>_doc_needs ----------------------------------

def _docs_sphinx_module_impl(env, target):
    pkg = target.label.package
    doc = target.label.name + "_doc"
    info = target[SphinxModuleInfo]
    env.expect.that_str(info.html_dir.short_path).equals("{}/{}/html".format(pkg, doc))
    env.expect.that_str(info.own_html_dir.short_path).equals("{}/{}/_html".format(pkg, doc))
    env.expect.that_collection([m.path for m in info.transitive_modules.to_list()]).contains_exactly([
        "_main/{}/{}".format(pkg, doc),
        "_main/{}/{}".format(pkg, target.label.name.removesuffix("_de") + "_dep_doc"),
    ])

def _docs_sphinx_module_test(name):
    _docs_element(name + "_dep")
    _docs_element(name + "_de", deps = [":" + name + "_dep"])
    analysis_test(name = name, impl = _docs_sphinx_module_impl, target = ":" + name + "_de")

def _docs_serve_alias_impl(env, target):
    serve = env.ctx.label.same_package_label(env.ctx.label.name + "_de_doc.serve")
    env.expect.that_target(target).label().equals(serve)
    env.expect.that_str(target[DefaultInfo].files_to_run.executable.basename).equals(serve.name)

def _docs_serve_alias_test(name):
    _docs_element(name + "_de")
    analysis_test(name = name, impl = _docs_serve_alias_impl, target = ":" + name + "_de.serve")

def _docs_needs_impl(env, target):
    pkg = target.label.package
    dep_needs = _element_name(target, "_de_doc_needs") + "_dep_doc_needs"
    info = target[SphinxNeedsInfo]
    env.expect.that_str(info.needs_json_file.short_path).equals(
        "{}/{}/needs.json".format(pkg, target.label.name),
    )
    env.expect.that_collection(_short_paths(info.needs_json_files.to_list())).contains_exactly([
        "{}/{}/needs.json".format(pkg, target.label.name),
        "{}/{}/needs.json".format(pkg, dep_needs),
    ])

def _docs_needs_test(name):
    _docs_element(name + "_dep")
    _docs_element(name + "_de", deps = [":" + name + "_dep"])
    analysis_test(name = name, impl = _docs_needs_impl, target = ":" + name + "_de_doc_needs")

def _docs_facade_outputs_impl(env, target):
    env.expect.that_collection([file.basename for file in target[DefaultInfo].files.to_list()]).contains_exactly([
        target.label.name + "_verdict_test",
    ])
    env.expect.that_collection([file.basename for file in target[DefaultInfo].files.to_list()]).contains_none_of([
        "index.rst",
        "html",
        "de_traceability_config",
    ])
    env.expect.that_collection([file.basename for file in target[OutputGroupInfo].rules_score_docs.to_list()]).contains("html")
    env.expect.that_collection([file.basename for file in target[OutputGroupInfo].rules_score_rst.to_list()]).contains("index.rst")
    env.expect.that_collection([file.basename for file in target[OutputGroupInfo].score_index.to_list()]).contains("index.rst")
    env.expect.that_bool(CertifiedScope in target).equals(True)
    env.expect.that_bool(DependableElementInfo in target).equals(True)
    env.expect.that_bool(DependableElementLobsterInfo in target).equals(True)
    env.expect.that_bool(ForwardedAoUInfo in target).equals(True)
    env.expect.that_bool(SphinxIndexFileInfo in target).equals(True)
    env.expect.that_bool(SphinxDocsLibraryInfo in target).equals(True)

def _docs_facade_outputs_test(name):
    _docs_element(name + "_de")
    analysis_test(name = name, impl = _docs_facade_outputs_impl, target = ":" + name + "_de")

def _no_lobster_input_no_report_impl(env, target):
    env.expect.that_collection([f.basename for f in target[DefaultInfo].files.to_list()]).contains_exactly(["docs_dfa.rst"])

def _no_lobster_input_no_report_test(name):
    _docs_element(name + "_de")
    analysis_test(name = name, impl = _no_lobster_input_no_report_impl, target = ":" + name + "_de_da")

def dependable_element_docs_test_suite(name):
    """Registers the dependable_element documentation analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _no_lobster_input_no_report_test,
            _docs_index_outputs_test,
            _docs_index_file_test,
            _docs_sphinx_entry_point_test,
            _docs_all_sources_relocated_test,
            _docs_worker_gating_enabled_test,
            _docs_worker_gating_disabled_test,
            _docs_sphinx_module_test,
            _docs_serve_alias_test,
            _docs_needs_test,
            _docs_facade_outputs_test,
        ],
    )
