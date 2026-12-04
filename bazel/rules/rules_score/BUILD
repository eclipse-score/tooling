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

load("@bazel_skylib//rules:common_settings.bzl", "string_flag")
load("@pip_rules_score//:requirements.bzl", "requirement")
load("@rules_python//python:defs.bzl", "py_binary", "py_library")
load("@rules_python//python:pip.bzl", "compile_pip_requirements")
load("@rules_python//sphinxdocs:sphinx.bzl", "sphinx_build_binary")
load("@rules_python//sphinxdocs:sphinx_docs_library.bzl", "sphinx_docs_library")
load(
    "//bazel/rules/rules_score:rules_score.bzl",
    "sphinx_module",
)
load("//bazel/rules/rules_score:sphinx_toolchain.bzl", "sphinx_toolchain")
load("//lobster_bazel:lobster_bazel.bzl", "lobster_linker")

config_setting(
    name = "linux_x86_64",
    constraint_values = [
        "@platforms//os:linux",
        "@platforms//cpu:x86_64",
    ],
)

exports_files([
    "src/bazel_sphinx_needs.py",
    "templates/conf.template.py",
    "templates/dependable_element_index.template.rst",
    "templates/section_page.template.rst",
    "templates/unit.template.rst",
    "templates/component.template.rst",
    "templates/safety_analysis.template.rst",
    "templates/puml_diagram.template.rst",
])

# In order to update the requirements, change the `requirements.txt` file and run:
# `bazel run //:requirements_3_XX.update  --@@rules_python+//python/config_settings:python_version=3.XX`.
# This will update the `requirements_lock.txt` file.
# To upgrade all dependencies to their latest versions, run:
# `bazel run //:requirements_3_XX.update  --@@rules_python+//python/config_settings:python_version=3.XX -- --upgrade`.
[
    compile_pip_requirements(
        name = "requirements_3_{}".format(version),
        src = "requirements.in",
        python_version = "3.{}".format(version),
        requirements_txt = "requirements_3_{}.txt".format(version),
        tags = [
            "manual",
        ],
    )
    for version in [
        "11",
        "12",
    ]
]

# Deprecated RST requirement converter retained for compatibility.
py_library(
    name = "rst_to_trlc_lib",
    srcs = ["src/rst_to_trlc.py"],
    imports = ["src"],
    visibility = ["//visibility:public"],
)

py_binary(
    name = "rst_to_trlc",
    srcs = ["src/rst_to_trlc.py"],
    imports = ["src"],
    main = "src/rst_to_trlc.py",
    visibility = ["//visibility:public"],
)

# Arch-to-reqs-from-lobster tool: extracts requirements from component requirement .lobster files
# and generates an architecture.lobster item representing the component's allocation
py_binary(
    name = "arch_to_reqs_from_lobster",
    srcs = ["src/arch_to_reqs_from_lobster.py"],
    main = "src/arch_to_reqs_from_lobster.py",
    visibility = ["//visibility:public"],
)

# Safety-analysis page assembler: builds the failure-mode-centric safety_analysis.rst body
# in-process via the extended TRLCRST library and the FTA chains JSON from puml_cli.
py_binary(
    name = "safety_analysis_assembler",
    srcs = ["src/safety_analysis_assembler.py"],
    imports = ["src"],
    main = "src/safety_analysis_assembler.py",
    visibility = ["//visibility:public"],
    deps = [
        "@trlc//tools/trlc_rst:trlc_rst_lib",
    ],
)

# TRLC plugin checks: modules defining check(symbols, mh), run by trlc_check_runner when named with --check
py_library(
    name = "trlc_checks",
    srcs = [
        "src/trlc_checks/__init__.py",
        "src/trlc_checks/asil_coverage_check.py",
        "src/trlc_checks/version_pin_check.py",
    ],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = ["@trlc//trlc"],
)

# trlc CLI extended with the plugin checks named with --check (see src/trlc_check_runner.py)
py_binary(
    name = "trlc_check_runner",
    srcs = ["src/trlc_check_runner.py"],
    imports = ["src"],
    main = "src/trlc_check_runner.py",
    visibility = ["//visibility:public"],
    deps = [
        ":trlc_checks",
        "@trlc//trlc",
    ],
)

# AoU forwarding filter: filters received AoU lobster entries for chain-forwarding
py_binary(
    name = "aou_forwarding_to_lobster",
    srcs = ["src/aou_forwarding_to_lobster.py"],
    imports = ["src"],
    main = "src/aou_forwarding_to_lobster.py",
    visibility = ["//visibility:public"],
    deps = [
        "@lobster//lobster/common",
        requirement("pyyaml"),
    ],
)

# Counterpart of lobster-trlc for requirements exported by Sphinx-Needs (needs.json)
py_binary(
    name = "lobster_sphinx_needs",
    srcs = ["src/lobster_sphinx_needs.py"],
    imports = ["src"],
    main = "src/lobster_sphinx_needs.py",
    visibility = ["//visibility:public"],
    deps = [
        "@lobster//lobster/common",
        requirement("pyyaml"),
    ],
)

# Merges lobster files, collapsing the same item arriving via several paths
py_binary(
    name = "merge_lobster_items",
    srcs = ["src/merge_lobster_items.py"],
    imports = ["src"],
    main = "src/merge_lobster_items.py",
    visibility = ["//visibility:public"],
    deps = ["@lobster//lobster/common"],
)

# HTML merge tool
py_library(
    name = "sphinx_html_merge_lib",
    srcs = ["src/sphinx_html_merge.py"],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [requirement("pagefind_bin")],
)

py_binary(
    name = "sphinx_html_merge",
    srcs = ["src/sphinx_html_merge.py"],
    main = "src/sphinx_html_merge.py",
    visibility = ["//visibility:public"],
    deps = [requirement("pagefind_bin")],
)

py_library(
    name = "sphinx_module_ext",
    srcs = ["src/sphinx_module_ext.py"],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [
        ":bazel_sphinx_needs",
        ":sphinx_conf_helpers",
        requirement("sphinx"),
    ],
)

py_library(
    name = "score_theme",
    srcs = glob(["src/score_theme/*.py"]),
    data = glob([
        "src/score_theme/assets/**",
        "src/score_theme/logos/**",
        "src/score_theme/templates/**",
    ]),
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [
        requirement("pydata_sphinx_theme"),
        requirement("sphinx"),
    ],
)

py_library(
    name = "bazel_sphinx_needs",
    srcs = ["src/bazel_sphinx_needs.py"],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [
        requirement("sphinx"),
    ],
)

# Shared conf.py building blocks (hermetic plantuml/graphviz/FTA resolution,
# metamodel needs schema loading). Used by the default conf.template.py and
# available to any consumer who supplies their own conf_template.
py_library(
    name = "sphinx_conf_helpers",
    srcs = ["src/sphinx_conf_helpers.py"],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [
        ":bazel_sphinx_needs",
        requirement("sphinx"),
    ],
)

# ---------------------------------------------------------------------------
# Tool reference pages: each README.md is renamed to <name>.md via
# renamed_srcs on sphinx_module. No sphinx_docs_library needed for renames —
# sphinx_docs_library only strips/prepends directory segments and cannot rename
# basenames.
# ---------------------------------------------------------------------------

# Assets referenced by ai_checker/README.md (relative ![](_assets/*.svg) links).
# These need directory-prefix stripping, not renaming → sphinx_docs_library is correct here.
sphinx_docs_library(
    name = "tool_readme_ai_checker_assets",
    srcs = ["//validation/ai_checker:doc_assets"],
    prefix = "docs/reference/tools/",
    strip_prefix = "validation/ai_checker/",
)

# Validation specifications — same source dir, no rename needed.
sphinx_docs_library(
    name = "validation_specs",
    srcs = ["//validation/core:specifications"],
    prefix = "docs/reference/tools/specs/",
    strip_prefix = "validation/core/docs/specifications/",
)

# PlantUML diagrams referenced by clickable_plantuml/README.md
# (relative links like `docs/assets/clickable_plantuml_pipeline.puml`).
sphinx_docs_library(
    name = "clickable_plantuml_doc_assets",
    srcs = ["//plantuml/sphinx/clickable_plantuml:doc_assets"],
    prefix = "docs/reference/tools/",
    strip_prefix = "plantuml/sphinx/clickable_plantuml/",
)

# Source files from the standalone minimal example, mapped into the Sphinx
# source tree so that general.rst can reference them via literalinclude.
sphinx_docs_library(
    name = "minimal_example_srcs",
    srcs = ["//bazel/rules/rules_score/examples/minimal:doc_sources"],
    prefix = "docs/examples/minimal/",
    strip_prefix = "bazel/rules/rules_score/examples/minimal/",
)

sphinx_module(
    name = "rules_score_doc",
    testonly = True,
    srcs = glob(
        [
            "docs/**/*.rst",
            "docs/**/*.puml",
            "docs/**/*.md",
            "docs/**/*.svg",
            "docs/**/*.png",
        ],
        allow_empty = True,
    ) + [
        "//bazel/rules/rules_score/docs/requirements:potential_errors_rst",
        "//bazel/rules/rules_score/docs/requirements:tool_requirements_rst",
        "//bazel/rules/rules_score/docs/requirements:traceability_rst",
        "//bazel/rules/rules_score/docs/requirements:use_cases_rst",
    ],
    docs_library_deps = [
        ":minimal_example_srcs",
        ":tool_readme_ai_checker_assets",
        ":validation_specs",
        ":clickable_plantuml_doc_assets",
    ],
    extra_opts = [
        "-Dhtml_theme_options.github_url=https://github.com/eclipse-score/tooling",
        "-Dscore_llms_txt=1",
        # Published next to this site by examples/build_example_docs.sh.
        "-Dscore_search_merge_indexes=examples/minimal,examples/some_other_library,examples/seooc,examples/integrator",
    ],
    index = "docs/index.rst",
    renamed_srcs = {
        "//plantuml/parser:readme_md": "docs/reference/tools/plantuml_parser.md",
        "//validation/core:README.md": "docs/reference/tools/validation_core.md",
        "//validation/ai_checker:readme_md": "docs/reference/tools/ai_checker.md",
        "//plantuml/sphinx/clickable_plantuml:readme_md": "docs/reference/tools/clickable_plantuml.md",
        "//lobster_bazel:readme_md": "docs/reference/tools/lobster_bazel.md",
        "//manual_analysis:readme_md": "docs/reference/tools/manual_analysis.md",
        "//validation/core/docs/requirements:requirements_rst": "docs/requirements/validation_core_requirements_rst.rst",
    },
    visibility = ["//visibility:public"],
)

# Dependency set for the default Sphinx build binary. Extracted into its own
# py_library so score_sphinx_toolchain() (sphinx_toolchain.bzl) can pull it in
# as a base for consumers who only want to add extensions, without
# copy-pasting this list.
py_library(
    name = "sphinx_base_deps",
    visibility = ["//visibility:public"],
    deps = [
        ":score_theme",
        ":sphinx_conf_helpers",
        ":sphinx_module_ext",
        "@lobster//sphinx_lobster:sphinx_lobster_builder",
        "@score_tooling//plantuml/sphinx/clickable_plantuml",
        "@trlc//tools/sphinx/extensions/trlc",
        requirement("sphinx"),
        requirement("sphinx_needs"),
        requirement("sphinx_design"),
        requirement("sphinx_llms_txt"),
        requirement("sphinx_rtd_theme"),
        requirement("myst_parser"),
        requirement("readthedocs_sphinx_ext"),
        requirement("sphinxcontrib-umlet"),
        requirement("sphinxcontrib-plantuml"),
    ],
)

# Built from rules_python's own sphinx_build.py (persistent-worker/param-file
# support included) rather than a score_tooling wrapper -- see
# sphinx_toolchain.bzl's score_sphinx_toolchain docstring.
sphinx_build_binary(
    name = "raw_build",
    visibility = ["//visibility:public"],
    deps = [":sphinx_base_deps"],
)

sphinx_toolchain(
    name = "default_toolchain",
    sphinx = ":raw_build",
)

toolchain_type(
    name = "toolchain_type",
    visibility = ["//visibility:public"],
)

toolchain(
    name = "sphinx_default_toolchain",
    toolchain = ":default_toolchain",
    toolchain_type = ":toolchain_type",
)

# ---------------------------------------------------------------------------
# Lobster traceability – rules_score Bazel implementation
# ---------------------------------------------------------------------------

filegroup(
    name = "bzl_srcs",
    srcs = glob(["*.bzl"]),
)

filegroup(
    name = "py_srcs",
    srcs = glob(["src/*.py"]),
)

lobster_linker(
    name = "rules_score_impl",
    srcs = [
        ":bzl_srcs",
        ":py_srcs",
        "//bazel/rules/rules_score/private:bzl_srcs",
    ],
    visibility = [
        "//bazel/rules/rules_score/docs/requirements:__pkg__",
        "//docs/processes:__pkg__",
    ],
)

# ---------------------------------------------------------------------------
# Build setting: verbosity level for all rules_score tools
# ---------------------------------------------------------------------------

string_flag(
    name = "verbosity",
    build_setting_default = "warn",
    values = [
        "warn",
        "info",
        "debug",
        "trace",
    ],
    visibility = ["//visibility:public"],
)
