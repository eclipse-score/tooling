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
load("@rules_python//python:defs.bzl", "py_binary", "py_library", "py_test")
load("@rules_python//python:pip.bzl", "compile_pip_requirements")
load("@rules_python//sphinxdocs:sphinx.bzl", "sphinx_build_binary")
load("@rules_python//sphinxdocs:sphinx_docs_library.bzl", "sphinx_docs_library")
load("@rules_python//sphinxdocs:sphinx_stardoc.bzl", "sphinx_stardoc")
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
    "trlc_pages.bzl",
    "test_trace_pages.bzl",
    "src/bazel_sphinx_needs.py",
    "src/sphinx_server.py",
    "templates/conf.template.py",
    "templates/safety_analysis.template.rst",
    # Deprecated, unused since the documentation layout rework; removed in 4.0.0.
    "templates/dependable_element_index.template.rst",
    "templates/puml_diagram.template.rst",
    "templates/section_page.template.rst",
])

# Derived from / Verified by tags and test code snapshots for generated TRLC pages
# (test_trace_pages.bzl).
py_library(
    name = "traceability_pages_lib",
    srcs = ["src/traceability_pages.py"],
    imports = ["src"],
)

py_binary(
    name = "traceability_pages",
    srcs = ["src/traceability_pages.py"],
    main = "src/traceability_pages.py",
    visibility = ["//visibility:public"],
)

py_test(
    name = "traceability_pages_test",
    size = "small",
    srcs = ["src/traceability_pages_test.py"],
    imports = ["src"],
    main = "src/traceability_pages_test.py",
    deps = [":traceability_pages_lib"],
)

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

# --log-level option shared by the command-line tools below.
py_library(
    name = "tool_logging",
    srcs = ["src/tool_logging.py"],
    imports = ["src"],
)

# Deprecated RST requirement converter retained for compatibility.
py_library(
    name = "rst_to_trlc_lib",
    srcs = ["src/rst_to_trlc.py"],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [":tool_logging"],
)

py_binary(
    name = "rst_to_trlc",
    srcs = ["src/rst_to_trlc.py"],
    imports = ["src"],
    main = "src/rst_to_trlc.py",
    visibility = ["//visibility:public"],
    deps = [":tool_logging"],
)

# Arch-to-reqs-from-lobster tool: extracts requirements from component requirement .lobster files
# and generates an architecture.lobster item representing the component's allocation
py_binary(
    name = "arch_to_reqs_from_lobster",
    srcs = ["src/arch_to_reqs_from_lobster.py"],
    imports = ["src"],
    main = "src/arch_to_reqs_from_lobster.py",
    visibility = ["//visibility:public"],
    deps = ["@lobster//lobster/common"],
)

# `DiagramRender` action of architectural_design and unit_design (private/diagram_svgs.bzl)
py_binary(
    name = "diagram_render",
    srcs = ["src/diagram_render.py"],
    imports = ["src"],
    main = "src/diagram_render.py",
    visibility = ["//visibility:public"],
    deps = [
        ":plantuml_process",
        ":sphinx_conf_helpers",
        "//plantuml/sphinx/clickable_plantuml:puml_source",
    ],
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
        ":tool_logging",
        "@trlc//tools/trlc_rst:trlc_rst_lib",
    ],
)

# Unit page "Tests" section: the test cases of the unit's gtest.lobster as an RST fragment.
py_binary(
    name = "unit_tests_page",
    srcs = ["src/unit_tests_page.py"],
    imports = ["src"],
    main = "src/unit_tests_page.py",
    visibility = ["//visibility:public"],
    deps = [
        "//bazel/rules/rules_score/src/test_case_coverage:read_gtest_lobster",
        "//tools/lobster_rst_report:gtest_instances",
    ],
)

# TRLC plugin checks: modules defining check(symbols, mh), run by trlc_check_runner when named with --check
py_library(
    name = "trlc_checks",
    srcs = [
        "src/trlc_checks/__init__.py",
        "src/trlc_checks/asil_coverage_check.py",
        "src/trlc_checks/safety_analysis_check.py",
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
        ":tool_logging",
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
        ":tool_logging",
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
    deps = [
        ":tool_logging",
        "@lobster//lobster/common",
    ],
)

# Points lobster items of generated TRLC back at their diagram source
py_binary(
    name = "lobster_relocate",
    srcs = ["src/lobster_relocate.py"],
    imports = ["src"],
    main = "src/lobster_relocate.py",
    visibility = ["//visibility:public"],
    deps = [
        ":tool_logging",
        "@lobster//lobster/common",
        "@trlc//trlc",
    ],
)

# HTML merge tool
py_library(
    name = "sphinx_html_merge_lib",
    srcs = ["src/sphinx_html_merge.py"],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [
        ":tool_logging",
        requirement("pagefind_bin"),
    ],
)

py_binary(
    name = "sphinx_html_merge",
    srcs = ["src/sphinx_html_merge.py"],
    main = "src/sphinx_html_merge.py",
    visibility = ["//visibility:public"],
    deps = [
        ":tool_logging",
        requirement("pagefind_bin"),
    ],
)

py_library(
    name = "sphinx_module_ext",
    srcs = [
        "src/plantuml_lexer.py",
        "src/sphinx_module_ext.py",
        "src/trlc_lexer.py",
    ],
    imports = ["src"],
    visibility = ["//visibility:public"],
    deps = [
        ":bazel_sphinx_needs",
        ":sphinx_conf_helpers",
        requirement("pygments"),
        requirement("sphinx"),
    ],
)

py_library(
    name = "plantuml_process",
    srcs = ["src/plantuml_process.py"],
    imports = ["src"],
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
    prefix = "docs/development/validator_specs/",
    strip_prefix = "validation/core/docs/specifications/",
)

sphinx_docs_library(
    name = "validator_model_patterns",
    testonly = True,
    srcs = [
        "//validation/core/integration_test/class_design_implementation/negative_conflicting_class_redeclaration:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/negative_duplicate_class_id_case:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/negative_group_not_cpp_namespace:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/negative_method_missing:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/negative_template_missing_in_design:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/negative_template_parameter_mismatch:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_class_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_class_template_forms:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_conversion_operators:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_east_const_types:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_free_function_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_keyword_operators:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_method_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_method_final_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_method_inheritance_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_method_template_pack_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_move_only_function_defined_primary:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_namespace_package_forms:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_overview_and_detail_merge:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_partial_specializations_share_design_id:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_relationship_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_return_multiplicities:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_scoped_type_names:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_top_level_const_features:documentation_sources",
        "//validation/core/integration_test/class_design_implementation/positive_variable_features:documentation_sources",
        "//validation/core/integration_test/class_design_sequence/positive_participant_inheritance_cycle:documentation_sources",
        "//validation/core/integration_test/class_design_sequence/positive_participant_multilevel_inherited_method_match:documentation_sources",
        "//validation/core/integration_test/class_design_sequence/positive_participant_skipped_messages:documentation_sources",
        "//validation/core/integration_test/sequence_design/negative_gate_message_undeclared_method:documentation_sources",
        "//validation/core/integration_test/sequence_design/positive_callback_registration:documentation_sources",
        "//validation/core/integration_test/sequence_design/positive_create_message:documentation_sources",
        "//validation/core/integration_test/sequence_design/positive_create_statement:documentation_sources",
        "//validation/core/integration_test/sequence_design/positive_external_participant:documentation_sources",
        "//validation/core/integration_test/sequence_design/positive_gate_message_declared_method:documentation_sources",
    ],
    prefix = "docs/patterns/",
    strip_prefix = "validation/core/integration_test/",
)

py_binary(
    name = "generate_validator_findings",
    srcs = ["src/validator_findings.py"],
    imports = ["src"],
    main = "src/validator_findings.py",
    visibility = ["//bazel/rules/rules_score/src/tests:__pkg__"],
)

genrule(
    name = "validator_findings",
    srcs = ["//validation/core:validator_finding_specifications"],
    outs = ["docs/reference/findings.md"],
    cmd = "$(location :generate_validator_findings) --output $@ $(SRCS)",
    tools = [":generate_validator_findings"],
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
    srcs = [
        "//bazel/rules/rules_score/examples/minimal:doc_sources",
        "//bazel/rules/rules_score/examples/minimal/bazel/toolchains:BUILD",
    ],
    prefix = "docs/examples/minimal/",
    strip_prefix = "bazel/rules/rules_score/examples/minimal/",
)

# The API reference and the documentation site are built from the root module
# only: stardoc needs the .bzl sources of @lobster, @trlc and rules_python's
# sphinxdocs, which upstream does not expose; MODULE.bazel adds them with
# root-only overrides. Targets are tagged "manual" so that wildcards in
# consumer workspaces skip them; the tests that use them run via
# //bazel/rules/rules_score/src/tests:root_only_tests.
_ROOT_ONLY_TAGS = ["manual"]

_API_BZL_DEPS = [
    ":bzl_srcs",
    "//bazel/rules/rules_score/private:bzl_srcs",
    "//cpp/libclang:cpp_parser.bzl",
    "//cpp/libclang:libclang_toolchain.bzl",
    "//tools/lobster_rst_report:source_links.bzl",
    "@bazel_skylib//lib:paths",
    "@bazel_skylib//rules:common_settings",
    "@lobster//:lobster.bzl",
    "@lobster//bazel:providers.bzl",
    "@lobster//bazel/private:gtest_report.bzl",
    "@lobster//bazel/private:lobster_gtest.bzl",
    "@lobster//bazel/private:lobster_raw.bzl",
    "@lobster//bazel/private:lobster_test.bzl",
    "@lobster//bazel/private:lobster_trlc.bzl",
    "@rules_cc//cc:action_names_bzl",
    "@rules_cc//cc/common",
    "@rules_python//python:py_binary_bzl",
    "@rules_python//sphinxdocs:sphinx_bzl",
    "@rules_python//sphinxdocs:sphinx_docs_library_bzl",
    "@rules_python//sphinxdocs/private:sphinx_docs_library_info_bzl",
    "@rules_rust//rust:bzl_lib",
    "@tooling_provenance//:provenance.bzl",
    "@trlc//:trlc.bzl",
]

sphinx_stardoc(
    name = "rules_score_api",
    testonly = True,
    src = "rules_score.bzl",
    output = "docs/reference/api/rules_score.md",
    public_load_path = "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    tags = _ROOT_ONLY_TAGS,
    deps = _API_BZL_DEPS,
)

sphinx_stardoc(
    name = "sphinx_toolchain_api",
    testonly = True,
    src = "sphinx_toolchain.bzl",
    output = "docs/reference/api/sphinx_toolchain.md",
    public_load_path = "@score_tooling//bazel/rules/rules_score:sphinx_toolchain.bzl",
    tags = _ROOT_ONLY_TAGS,
    deps = _API_BZL_DEPS,
)

filegroup(
    name = "rules_score_api_test_data",
    testonly = True,
    srcs = [":rules_score_api"],
    tags = _ROOT_ONLY_TAGS,
    visibility = ["//bazel/rules/rules_score/src/tests:__pkg__"],
)

filegroup(
    name = "sphinx_toolchain_api_test_data",
    testonly = True,
    srcs = [":sphinx_toolchain_api"],
    tags = _ROOT_ONLY_TAGS,
    visibility = ["//bazel/rules/rules_score/src/tests:__pkg__"],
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
        ":validator_findings",
        "//bazel/rules/rules_score/docs/requirements:potential_errors_rst",
        "//bazel/rules/rules_score/docs/requirements:tool_requirements_rst",
        "//bazel/rules/rules_score/docs/requirements:traceability_rst",
        "//bazel/rules/rules_score/docs/requirements:use_cases_rst",
    ],
    docs_library_deps = [
        ":minimal_example_srcs",
        ":rules_score_api",
        ":sphinx_toolchain_api",
        ":tool_readme_ai_checker_assets",
        ":validator_model_patterns",
        ":validation_specs",
        ":clickable_plantuml_doc_assets",
        "@rules_score_example_sources//:example_sources",
    ],
    extra_opts = [
        "-W",
        "-Dhtml_theme_options.github_url=https://github.com/eclipse-score/tooling",
        "-Dscore_bzl_domain=1",
        "-Dscore_llms_txt=1",
        "-Dscore_version_switcher=1",
        "-Dscore_edit_links=1",
        "-Dhtml_theme_options.show_toc_level=2",
        "-Dhtml_context.github_user=eclipse-score",
        "-Dhtml_context.github_repo=tooling",
        "-Dhtml_context.github_version=main",
        "-Dhtml_context.doc_path=bazel/rules/rules_score/docs",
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
    tags = _ROOT_ONLY_TAGS,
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
        "@rules_python//sphinxdocs/src/sphinx_bzl",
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
# Build settings: logo of the HTML documentation (default: the S-CORE logo)
# ---------------------------------------------------------------------------

filegroup(name = "default_logo")

label_flag(
    name = "logo",
    build_setting_default = ":default_logo",
    visibility = ["//visibility:public"],
)

label_flag(
    name = "logo_dark",
    build_setting_default = ":default_logo",
    visibility = ["//visibility:public"],
)

# ---------------------------------------------------------------------------
# Build settings: repository the HTML documentation was generated from
# ---------------------------------------------------------------------------

# Web URL of the repository: target of the GitHub icon.
string_flag(
    name = "repository_url",
    build_setting_default = "",
    visibility = ["//visibility:public"],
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
