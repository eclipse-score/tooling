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
"""TL2 tests of the sphinx_module analysis contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load("@score_tooling//bazel/rules/rules_score:providers.bzl", "SphinxModuleInfo", "SphinxNeedsInfo")
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "sphinx_module")
load("//lib:analysis.bzl", "file_write_json", "find_action", "flag_value", "inputs_of", "outputs_of")

_INDEX = "index.rst"
_DIAMOND = ["a", "b", "c", "d"]

def _module(name, deps = [], **kwargs):
    """sphinx_module with the shared index.rst as its only source."""
    util.helper_target(
        sphinx_module,
        name = name,
        srcs = [_INDEX],
        index = _INDEX,
        deps = deps,
        **kwargs
    )
    return ":" + name

def _diamond(name):
    """Modules a -> (b, c), b -> (c, d), c -> d; d is reachable via b and c. Returns a's label."""
    _module(name + "_d")
    _module(name + "_c", deps = [":" + name + "_d"])
    _module(name + "_b", deps = [":" + name + "_c", ":" + name + "_d"])
    return _module(name + "_a", deps = [":" + name + "_b", ":" + name + "_c"])

def _module_name(target, subject_suffix, module_suffix):
    """Name of the fixture module `<prefix><module_suffix>` next to the subject `<prefix><subject_suffix>`."""
    return target.label.name[:-len(subject_suffix)] + module_suffix

def _module_path(target, module):
    """Merged-site path `_main/<package>/<module>` of a module in the subject's package."""
    return "_main/{}/{}".format(target.label.package, module)

def _flag_values(argv, flag):
    return [argv[i + 1] for i in range(len(argv) - 1) if argv[i] == flag]

def _expected_sphinx_argv(source_dir, output_dir, config_dir, builder, parallel):
    return [source_dir, output_dir, "-c", config_dir, "-b", builder, "-T"] + (
        ["--jobs", "auto"] if parallel else []
    ) + ["--doctree-dir", output_dir + "_" + builder + "_doctrees", "-q"]

def _sphinx_argv_cases(env, html, needs, html_parallel):
    """Asserts the full SphinxHtmlBuild/SphinxNeedsBuild argv of module `html` and its `needs` target."""
    pkg = html.label.package
    root = html[SphinxModuleInfo].own_html_dir.root.path
    html_dir = "{}/{}/{}".format(root, pkg, html.label.name)
    needs_dir = "{}/{}/{}".format(root, pkg, needs.label.name)
    for target, mnemonic, expected in [
        (html, "SphinxHtmlBuild", _expected_sphinx_argv(html_dir, html_dir + "/_html", html_dir, "html", html_parallel)),
        (needs, "SphinxNeedsBuild", _expected_sphinx_argv(pkg, needs_dir, needs_dir, "needs", True)),
    ]:
        action = find_action(env, target, mnemonic)
        if action == None:
            continue
        env.expect.where(mnemonic = mnemonic).that_str(action.argv[0]).equals(root + "/score_toolchain_binary")
        env.expect.where(mnemonic = mnemonic).that_collection(action.argv[1:]).contains_exactly(expected).in_order()

# Merged HTML site: providers and the flat, deduplicated merge of the diamond.
def _html_merge_impl(env, target):
    pkg = target.label.package
    info = target[SphinxModuleInfo]
    root = info.own_html_dir.root.path
    modules = {key: _module_name(target, "_a", "_" + key) for key in _DIAMOND}

    env.expect.that_target(target).default_outputs().contains_exactly(["{}/{}/html".format(pkg, modules["a"])])
    env.expect.that_str(info.html_dir.short_path).equals("{}/{}/html".format(pkg, modules["a"]))
    env.expect.that_str(info.own_html_dir.short_path).equals("{}/{}/_html".format(pkg, modules["a"]))

    transitive = info.transitive_modules.to_list()
    env.expect.that_collection(transitive).has_size(4)
    env.expect.that_collection(
        ["{}={}".format(m.path, m.own_html_dir.short_path) for m in transitive],
    ).contains_exactly([
        "{}={}/{}/_html".format(_module_path(target, modules[key]), pkg, modules[key])
        for key in _DIAMOND
    ])

    action = find_action(env, target, "SphinxHtmlMerge", "html")
    if action == None:
        return
    argv = action.argv
    env.expect.that_str(flag_value(argv, "--output")).equals(info.html_dir.path)
    env.expect.that_str(flag_value(argv, "--main")).equals(info.own_html_dir.path)
    env.expect.that_str(flag_value(argv, "--log-level")).equals("warn")
    env.expect.that_collection(_flag_values(argv, "--dep")).contains_exactly([
        "{}:{}/{}/{}/_html".format(_module_path(target, modules[key]), root, pkg, modules[key])
        for key in ["b", "c", "d"]
    ])
    env.expect.that_collection(_flag_values(argv, "--extra-static")).contains_exactly([])

def _html_merge_test(name):
    analysis_test(name = name, impl = _html_merge_impl, target = _diamond(name))

# Phase 1: needs.json of a module and its transitive dependencies.
def _needs_impl(env, target):
    pkg = target.label.package
    info = target[SphinxNeedsInfo]
    modules = {key: _module_name(target, "_a_needs", "_" + key) for key in _DIAMOND}
    needs_json = {key: "{}/{}_needs/needs.json".format(pkg, modules[key]) for key in _DIAMOND}

    env.expect.that_str(info.needs_json_file.short_path).equals(needs_json["a"])
    env.expect.that_collection(
        [f.short_path for f in info.needs_json_files.to_list()],
    ).contains_exactly(needs_json.values())
    env.expect.that_target(target).default_outputs().contains_exactly(needs_json.values())
    env.expect.that_collection(
        ["{}={}".format(m.path, m.needs_json_file.short_path) for m in info.needs_modules.to_list()],
    ).contains_exactly([
        "{}={}".format(_module_path(target, modules[key]), needs_json[key])
        for key in _DIAMOND
    ])
    env.expect.that_collection(
        [f.short_path for f in outputs_of(env, target, "SphinxNeedsBuild", "needs.json")],
    ).contains_exactly([needs_json["a"]])

def _needs_test(name):
    _diamond(name)
    analysis_test(name = name, impl = _needs_impl, target = ":" + name + "_a_needs")

# Phase 2: the HTML pass reads the transitive needs.json of its dependencies as external needs.
def _external_needs_impl(env, target):
    pkg = target.label.package
    root = target[SphinxModuleInfo].own_html_dir.root.path
    modules = {key: _module_name(target, "_a", "_" + key) for key in _DIAMOND}
    needs_json = {key: "{}/{}/{}_needs/needs.json".format(root, pkg, modules[key]) for key in ["b", "c", "d"]}

    external = file_write_json(env, target, "needs_external_needs.json")
    env.expect.that_dict(external).contains_exactly({
        _module_path(target, modules[key]): {
            "base_url": _module_path(target, modules[key]),
            "json_path": needs_json[key],
            "id_prefix": "",
            "css_class": "",
            "version": "1.0",
        }
        for key in ["b", "c", "d"]
    })

    inputs = [f.path for f in inputs_of(env, target, "SphinxHtmlBuild", "_html")]
    env.expect.that_collection(inputs).contains_at_least(needs_json.values() + [
        "{}/{}/{}/needs_external_needs.json".format(root, pkg, modules["a"]),
        "{}/{}/{}/conf.py".format(root, pkg, modules["a"]),
        "{}/{}/{}/index.rst".format(root, pkg, modules["a"]),
    ])
    env.expect.that_collection(inputs).contains_none_of([
        "{}/{}/{}_needs/needs.json".format(root, pkg, modules["a"]),
    ])

def _external_needs_test(name):
    analysis_test(name = name, impl = _external_needs_impl, target = _diamond(name))

# conf.py is generated per pass from the registered toolchain's template.
def _conf_impl(env, targets):
    pkg = targets.html.label.package
    for target, output, project, builder in [
        (targets.html, "conf_test_mod/conf.py", "Conf Test Mod", "html"),
        (targets.needs, "conf_test_mod_needs/conf.py", "Conf Test Mod Needs", "needs"),
    ]:
        action = find_action(env, target, "TemplateExpand", "conf.py")
        if action == None:
            continue
        env.expect.where(builder = builder).that_target(target).default_outputs().contains_exactly(
            ["{}/{}".format(pkg, output)],
        )
        env.expect.where(builder = builder).that_dict(action.substitutions).contains_exactly({
            "{PROJECT_NAME}": project,
            "{BUILDER}": builder,
        })
        env.expect.where(builder = builder).that_collection(
            [f.short_path for f in action.inputs.to_list()],
        ).contains_exactly(["template/conf.template.py"])

def _conf_test(name):
    _module(name + "_mod")
    analysis_test(
        name = name,
        impl = _conf_impl,
        targets = {"html": ":" + name + "_mod_conf", "needs": ":" + name + "_mod_needs_conf"},
    )

# Sphinx argv of both passes; the executable is this module's registered //:score_toolchain binary.
def _sphinx_argv_impl(env, targets):
    _sphinx_argv_cases(env, targets.html, targets.needs, html_parallel = True)

def _sphinx_argv_test(name):
    _module(name + "_mod")
    analysis_test(
        name = name,
        impl = _sphinx_argv_impl,
        targets = {"html": ":" + name + "_mod", "needs": ":" + name + "_mod_needs"},
    )

# allow_persistent_workers drops --jobs auto from the HTML pass only.
def _worker_gating_impl(env, targets):
    _sphinx_argv_cases(env, targets.html, targets.needs, html_parallel = False)

def _worker_gating_test(name):
    _module(name + "_mod", allow_persistent_workers = True)
    analysis_test(
        name = name,
        impl = _worker_gating_impl,
        targets = {"html": ":" + name + "_mod", "needs": ":" + name + "_mod_needs"},
    )

# <name>.serve is a py_binary carrying the merged HTML site in its runfiles.
def _serve_impl(env, target):
    module = target.label.name.removesuffix(".serve")
    env.expect.that_str(target[DefaultInfo].files_to_run.executable.short_path).equals(
        "{}/{}".format(target.label.package, target.label.name),
    )
    env.expect.that_target(target).runfiles().contains(
        "_main/{}/{}/html".format(target.label.package, module),
    )

def _serve_test(name):
    _module(name + "_mod")
    analysis_test(name = name, impl = _serve_impl, target = ":" + name + "_mod.serve")

# The logo flag hands the image to Sphinx; without it the theme keeps its own.
def _logo_impl(env, targets):
    action = find_action(env, targets.custom, "SphinxHtmlBuild")
    if action != None:
        env.expect.that_str(action.env.get("SCORE_LOGO", "")).equals("{}/logo.svg".format(targets.custom.label.package))
        env.expect.that_collection([f.basename for f in action.inputs.to_list()]).contains("logo.svg")
    default = find_action(env, targets.default, "SphinxHtmlBuild")
    if default != None:
        env.expect.that_bool("SCORE_LOGO" in default.env).equals(False)

def _logo_test(name):
    _module(name + "_mod")
    analysis_test(
        name = name,
        impl = _logo_impl,
        targets = {"custom": ":" + name + "_mod", "default": ":" + name + "_mod"},
        attrs = {
            "custom": {"@config_settings": {str(Label("@score_tooling//bazel/rules/rules_score:logo")): Label(":logo.svg")}},
            "default": {},
        },
    )

# The repository URL flag reaches the theme; without it the theme gets none.
def _repository_url_impl(env, targets):
    action = find_action(env, targets.custom, "SphinxHtmlBuild")
    if action != None:
        env.expect.that_str(action.env.get("SCORE_REPOSITORY_URL", "")).equals("https://example.test/o/r")
    default = find_action(env, targets.default, "SphinxHtmlBuild")
    if default != None:
        env.expect.that_bool("SCORE_REPOSITORY_URL" in default.env).equals(False)

def _repository_url_test(name):
    _module(name + "_mod")
    analysis_test(
        name = name,
        impl = _repository_url_impl,
        targets = {"custom": ":" + name + "_mod", "default": ":" + name + "_mod"},
        attrs = {
            "custom": {"@config_settings": {str(Label("@score_tooling//bazel/rules/rules_score:repository_url")): "https://example.test/o/r"}},
            "default": {},
        },
    )

def sphinx_module_test_suite(name):
    """Registers the sphinx_module analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _html_merge_test,
            _needs_test,
            _external_needs_test,
            _conf_test,
            _sphinx_argv_test,
            _worker_gating_test,
            _serve_test,
            _logo_test,
            _repository_url_test,
        ],
    )
