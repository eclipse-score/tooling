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
"""TL2 tests of the architectural_design analysis contract (rules_testing)."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load("@score_tooling//bazel/rules/rules_score:providers.bzl", "ArchitecturalDesignInfo", "SphinxSourcesInfo")
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "architectural_design")
load("//lib:analysis.bzl", "doc_dests", "expect_failure_message", "file_content", "file_write_json", "flag_value", "inputs_of", "verdict_argv", "verdict_steps")

_MAIN_SEQ = Label("//artifacts/architectural_design:includes/dynamic/main_seq.puml")
_FOREIGN_FRAGMENT = Label("//fixtures/includes/other_pkg:frag.iuml")
_OTHER_REPO_DESIGN = [
    Label("@external_repo_unit//:design/seq/remote_seq.puml"),
    Label("@external_repo_unit//:design/seq/remote_seq.rst"),
    Label("@external_repo_unit//:design/frags/remote_frag.iuml"),
]
_PUBLIC_API_SRC = Label("//lib:fixtures/design.puml")
_API_DIAGRAM = Label("//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml")

# Same basename `foo.puml`; their directory-based stems both become `..._a_b__foo`.
_STEM_COLLISION = [
    "stem_collision/a/b/foo.puml",
    "stem_collision/a_b/foo.puml",
]

def _negative_test(name, impl, **kwargs):
    util.helper_target(architectural_design, name = name + "_design", **kwargs)
    analysis_test(name = name, impl = impl, target = ":" + name + "_design", expect_failure = True)

def _includes_foreign_package_impl(env, target):
    expect_failure_message(
        env,
        target,
        "{}: 'fixtures/includes/other_pkg/frag.iuml' lives outside package '{}'; ".format(
            target.label,
            target.label.package,
        ) +
        ".iuml fragments must live in the package of the target, or below it, " +
        "so their `!include` paths resolve when the docs are staged",
    )

def _includes_foreign_package_test(name):
    _negative_test(name, _includes_foreign_package_impl, dynamic = [_MAIN_SEQ, _FOREIGN_FRAGMENT])

def _includes_foreign_diagram_impl(env, target):
    expect_failure_message(
        env,
        target,
        "architectural_design {} view 'dynamic': 'artifacts/architectural_design/includes/dynamic/main_seq.puml' lives outside package '{}'; ".format(
            target.label,
            target.label.package,
        ) +
        "with `.iuml` fragments in the target, every diagram must live in the package of the target, " +
        "or below it, so `!include` paths resolve when the docs are staged",
    )

def _includes_foreign_diagram_test(name):
    _negative_test(name, _includes_foreign_diagram_impl, dynamic = [_MAIN_SEQ, "local.iuml"])

def _includes_generated_impl(env, target):
    fragment = "{}/{}.iuml".format(target.label.package, target.label.name[:-len("_design")] + "_generated")
    expect_failure_message(
        env,
        target,
        "{}: '{}' is generated; .iuml fragments must be source files, ".format(target.label, fragment) +
        "as the `!include` path of a diagram cannot name a generated file",
    )

def _includes_generated_test(name):
    util.helper_target(
        native.genrule,
        name = name + "_generated",
        outs = [name + "_generated.iuml"],
        cmd = "echo \"' generated\" > $@",
    )
    _negative_test(name, _includes_generated_impl, dynamic = [_MAIN_SEQ, ":" + name + "_generated.iuml"])

def _stem_collision_impl(env, target):
    expect_failure_message(
        env,
        target,
        "{label}: '{pkg}/stem_collision/a/b/foo.puml' and '{pkg}/stem_collision/a_b/foo.puml' ".format(
            label = target.label,
            pkg = target.label.package,
        ) +
        "both disambiguate to the output stem 'stem_collision_a_b__foo'; " +
        "rename one of these files so their stems differ",
    )

def _stem_collision_test(name):
    _negative_test(name, _stem_collision_impl, static = _STEM_COLLISION)

def _positive_design(name, **kwargs):
    util.helper_target(architectural_design, name = name + "_design", **kwargs)
    return ":" + name + "_design"

def _public_api_package_impl(env, target):
    actions = [action for action in target.actions if any([
        output.basename == "public_api.trlc"
        for output in action.outputs.to_list()
    ])]
    if len(actions) != 1:
        env.fail("expected one public API parser action, got {}".format(len(actions)))
        return
    env.expect.that_str(flag_value(actions[0].argv, "--api-package")).equals("example_api")

def _public_api_package_test(name):
    subject = _positive_design(name, public_api = [_API_DIAGRAM], package = "example_api")
    analysis_test(name = name, impl = _public_api_package_impl, target = subject)

def _missing_public_api_package_impl(env, target):
    expect_failure_message(env, target, "`package` is required with `public_api` diagrams")

def _missing_public_api_package_test(name):
    _negative_test(name, _missing_public_api_package_impl, public_api = [_API_DIAGRAM])

def _expect_staged_from(env, target, staged, source):
    """Expects `staged` (below the view directory) to be a symlink to `source` in the package."""
    env.expect.that_collection(
        [f.short_path for f in inputs_of(env, target, "Symlink", staged)],
    ).contains_exactly(["{}/{}".format(target.label.package, source)])

def _authored_compose_impl(env, target):
    env.expect.that_str(file_content(env, target, "static/authored/index.rst")).equals(
        ".. include:: index.rst.inc\n\n.. grid:: 1 2 2 3\n   :gutter: 3\n\n   .. grid-item-card:: :octicon:`package` Overview\n      :link: overview\n      :link-type: doc\n\n      :bdg-secondary:`Diagram`\n\n.. toctree::\n   :maxdepth: 1\n   :hidden:\n\n   overview\n",
    )
    _expect_staged_from(env, target, "static/authored/index.rst.inc", "authored/index.rst")

    # The deprecated `aux_srcs` hold the pages without a toctree entry: all but the view's root index.
    sources = target[SphinxSourcesInfo]
    env.expect.that_collection([f.short_path.rpartition("_docs/")[2] for f in sources.aux_srcs.to_list()]).contains_exactly([
        "static/authored/index.rst",
        "static/authored/overview.rst",
    ])
    env.expect.that_collection([f.basename for f in sources.srcs.to_list()]).contains_at_least(["index.rst", "index.rst.inc", "overview.puml"])

def _authored_compose_test(name):
    subject = _positive_design(name, static = ["authored/index.rst", "authored/overview.puml"])
    analysis_test(name = name, impl = _authored_compose_impl, target = subject)

# The authored page is staged as is; a generated wrapper for it would collide with the symlink.
def _authored_override_impl(env, target):
    _expect_staged_from(env, target, "static/authored_override/overview.rst", "authored_override/overview.rst")

def _authored_override_test(name):
    subject = _positive_design(name, static = ["authored_override/overview.puml", "authored_override/overview.rst"])
    analysis_test(name = name, impl = _authored_override_impl, target = subject)

def _diagram_free_impl(env, target):
    env.expect.that_str(file_content(env, target, "static/diagram_free/index.rst")).equals(
        "Diagram Free\n============\n\n.. include:: index.md.inc\n   :parser: myst_parser.sphinx_\n",
    )
    _expect_staged_from(env, target, "static/diagram_free/index.md.inc", "diagram_free/index.md")

def _diagram_free_test(name):
    subject = _positive_design(name, static = ["diagram_free/index.md"])
    analysis_test(name = name, impl = _diagram_free_impl, target = subject)

# Files of another repository stage below `_repos/<module>/` at their
# repository-relative path; fragments of both repositories coexist.
def _other_repo_staged_impl(env, target):
    for staged, source in [
        ("dynamic/_repos/external_repo_unit/design/seq/remote_seq.puml", _OTHER_REPO_DESIGN[0]),
        ("dynamic/_repos/external_repo_unit/design/seq/remote_seq.rst", _OTHER_REPO_DESIGN[1]),
        ("dynamic/_repos/external_repo_unit/design/frags/remote_frag.iuml", _OTHER_REPO_DESIGN[2]),
        ("dynamic/local.iuml", target.label.same_package_label("local.iuml")),
    ]:
        env.expect.that_collection(
            [f.owner for f in inputs_of(env, target, "Symlink", staged)],
        ).contains_exactly([source])

def _other_repo_staged_test(name):
    subject = _positive_design(name, dynamic = _OTHER_REPO_DESIGN + ["local.iuml"])
    analysis_test(name = name, impl = _other_repo_staged_impl, target = subject)

def _sarif_impl(env, target):
    env.expect.that_collection(
        [f.short_path.rpartition("/")[2] for f in target[OutputGroupInfo].sarif.to_list()],
    ).contains_exactly(["static.sarif", "public_api.sarif", "static_render.sarif", "public_api_render.sarif"])

def _sarif_test(name):
    subject = _positive_design(
        name,
        static = ["authored/overview.puml"],
        public_api = [_PUBLIC_API_SRC],
        package = "package_sarif",
    )
    analysis_test(name = name, impl = _sarif_impl, target = subject)

def _no_sarif_without_diagrams_impl(env, target):
    env.expect.that_collection(target[OutputGroupInfo].sarif.to_list()).contains_exactly([])

def _no_sarif_without_diagrams_test(name):
    subject = _positive_design(name, static = ["diagram_free/index.md"])
    analysis_test(name = name, impl = _no_sarif_without_diagrams_impl, target = subject)

def _validation_verdict_impl(env, target):
    info = target[ArchitecturalDesignInfo]
    env.expect.that_collection(info.validation_logs).contains_exactly([])
    env.expect.that_collection(
        [action.mnemonic for action in target.actions if action.mnemonic.endswith("Validate")],
    ).contains_exactly([])
    env.expect.that_str(
        target[DefaultInfo].files_to_run.executable.basename,
    ).equals(target.label.name + "_verdict_test")
    argv = verdict_argv(env, target, "validation_cli")
    env.expect.that_str(flag_value(argv, "--profile")).equals("architectural-design")
    env.expect.that_str(flag_value(argv, "--inputs")).contains("validation_inputs.json")
    env.expect.that_collection(argv).contains_none_of(["--warn-on-errors"])
    env.expect.that_str(info.maturity).equals("release")

    # Runfiles-relative paths: the verdict runs in the test's runfiles tree.
    inputs = json.decode(file_content(env, target, "validation_inputs.json"))
    env.expect.that_collection(inputs["component_diagrams"]).contains_exactly(
        [f.short_path for f in info.static.to_list()],
    )
    env.expect.that_collection(
        [f.short_path for f in target[DefaultInfo].default_runfiles.files.to_list()],
    ).contains_at_least([f.short_path for f in info.static.to_list()])

def _validation_verdict_test(name):
    subject = _positive_design(name, static = ["authored/overview.puml"])
    analysis_test(name = name, impl = _validation_verdict_impl, target = subject)

def _development_maturity_impl(env, target):
    env.expect.that_str(target[ArchitecturalDesignInfo].maturity).equals("development")
    env.expect.that_collection(verdict_argv(env, target, "validation_cli")).contains("--warn-on-errors")
    env.expect.that_bool(file_write_json(env, target, "static.json")["warn_only"]).equals(True)

def _development_maturity_test(name):
    subject = _positive_design(name, static = ["authored/overview.puml"], maturity = "development")
    analysis_test(name = name, impl = _development_maturity_impl, target = subject)

def _public_api_impl(env, target):
    info = target[ArchitecturalDesignInfo]
    env.expect.that_collection(
        [f.short_path for f in info.public_api_lobster_files.to_list()],
    ).has_size(1)

    # Evidence reaches the dependable element through providers; the default output is the verdict.
    executable = target[DefaultInfo].files_to_run.executable
    env.expect.that_collection(target[DefaultInfo].files.to_list()).contains_exactly([executable])
    env.expect.that_str(executable.basename).equals(target.label.name + "_verdict_test")

    trlc_argv = verdict_argv(env, target, "trlc_check_runner")
    env.expect.that_collection(trlc_argv).contains("--verify")
    env.expect.that_collection(trlc_argv).contains_none_of(["--warn-only"])
    trlc_files = [arg for arg in trlc_argv if arg != "--verify"]
    env.expect.that_collection([f.rpartition("/")[2] for f in trlc_files]).contains_exactly(
        ["score_requirements_model.rsl", "public_api.trlc"],
    ).in_order()
    runfiles = [f.short_path for f in target[DefaultInfo].default_runfiles.files.to_list()]
    env.expect.that_collection(runfiles).contains_at_least(trlc_files)

# `_public_api_trlc_test` is a deprecated, manual alias of the design; it exists only with `public_api`.
def _public_api_test(name):
    with_api = name + "_with_api"
    without_api = name + "_without_api"
    util.helper_target(
        architectural_design,
        name = with_api,
        public_api = [_PUBLIC_API_SRC],
        package = "package_pub_api",
        tags = ["propagated"],
    )
    util.helper_target(architectural_design, name = without_api, static = ["authored/overview.puml"])

    # Helper targets always carry `manual`; this one is incompatible instead, so `//...` skips it.
    untagged = name + "_untagged"
    architectural_design(
        name = untagged,
        public_api = [_PUBLIC_API_SRC],
        package = "package_pub_api_untagged",
        tags = ["propagated"],
        target_compatible_with = ["@platforms//:incompatible"],
    )
    rules = native.existing_rules()
    for design in (with_api, untagged):
        alias = rules[design + "_public_api_trlc_test"]
        if alias["kind"] != "test_suite":
            fail("{} is a {}, expected a test_suite".format(alias["name"], alias["kind"]))
        if list(alias["tests"]) != [":" + design]:
            fail("{} tests {}, expected only {}".format(alias["name"], alias["tests"], design))
        for tag in ("manual", "propagated"):
            if tag not in alias["tags"]:
                fail("{} lacks tag '{}'".format(alias["name"], tag))
        if not alias.get("deprecation"):
            fail("{} is not deprecated".format(alias["name"]))
    if without_api + "_public_api_trlc_test" in rules:
        fail("{} has no public_api but generates a public_api_trlc_test".format(without_api))
    analysis_test(name = name, impl = _public_api_impl, target = ":" + with_api)

def _public_api_development_impl(env, target):
    argv = verdict_argv(env, target, "trlc_check_runner")
    env.expect.that_collection(argv).contains("--verify")
    env.expect.that_collection(verdict_argv(env, target, "validation_cli")).contains("--warn-on-errors")

def _public_api_development_test(name):
    subject = _positive_design(
        name,
        public_api = [_PUBLIC_API_SRC],
        package = "package_pub_api_dev",
        maturity = "development",
    )
    analysis_test(name = name, impl = _public_api_development_impl, target = subject)

def _no_public_api_impl(env, target):
    env.expect.that_collection(verdict_steps(env, target).keys()).contains_exactly(["validation_cli"])

def _no_public_api_test(name):
    subject = _positive_design(name, static = ["authored/overview.puml"])
    analysis_test(name = name, impl = _no_public_api_impl, target = subject)

def _deprecated_testonly_impl(env, target):
    env.expect.that_str(
        flag_value(verdict_argv(env, target, "validation_cli"), "--profile"),
    ).equals("architectural-design")

def _deprecated_testonly_test(name):
    subject = _positive_design(name, static = ["authored/overview.puml"], testonly = False)
    analysis_test(name = name, impl = _deprecated_testonly_impl, target = subject)

def _drawn_diagrams_impl(env, target):
    env.expect.that_collection(
        [f.short_path.partition("_svg/")[2] for f in target[OutputGroupInfo].score_svg.to_list()],
    ).contains_exactly(["static/authored/overview.puml.score.svg", "dynamic/authored_override/overview.puml.score.svg"])
    env.expect.that_bool(file_write_json(env, target, "static.json")["warn_only"]).equals(False)

    # Each SVG stands beside its diagram in the docs tree.
    staged = [dest.partition("/dynamic/")[2] for dest in doc_dests(target[SphinxSourcesInfo]) if "/dynamic/" in dest]
    env.expect.that_collection(staged).contains_at_least(["authored_override/overview.puml", "authored_override/overview.puml.score.svg"])

    # One action per view, on the files of that view only.
    inputs = [f.short_path for f in inputs_of(env, target, "DiagramRender", "static/authored/overview.puml.score.svg")]
    env.expect.that_collection([path for path in inputs if path.startswith("analysis/") and path.endswith((".puml", ".rst"))]).contains_exactly(
        ["analysis/architectural_design/authored/overview.puml"],
    )

def _drawn_diagrams_test(name):
    subject = _positive_design(name, static = ["authored/overview.puml", "authored/index.rst"], dynamic = ["authored_override/overview.puml"])
    analysis_test(name = name, impl = _drawn_diagrams_impl, target = subject)

def _nothing_drawn_without_diagrams_impl(env, target):
    env.expect.that_collection(target[OutputGroupInfo].score_svg.to_list()).contains_exactly([])
    env.expect.that_collection([a for a in target.actions if a.mnemonic == "DiagramRender"]).contains_exactly([])

def _nothing_drawn_without_diagrams_test(name):
    subject = _positive_design(name, static = ["diagram_free/index.md"])
    analysis_test(name = name, impl = _nothing_drawn_without_diagrams_impl, target = subject)

def architectural_design_test_suite(name):
    """Registers the architectural_design analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _authored_compose_test,
            _authored_override_test,
            _diagram_free_test,
            _sarif_test,
            _no_sarif_without_diagrams_test,
            _drawn_diagrams_test,
            _nothing_drawn_without_diagrams_test,
            _public_api_package_test,
            _missing_public_api_package_test,
            _includes_foreign_package_test,
            _includes_foreign_diagram_test,
            _includes_generated_test,
            _other_repo_staged_test,
            _stem_collision_test,
            _validation_verdict_test,
            _development_maturity_test,
            _public_api_test,
            _public_api_development_test,
            _no_public_api_test,
            _deprecated_testonly_test,
        ],
    )
