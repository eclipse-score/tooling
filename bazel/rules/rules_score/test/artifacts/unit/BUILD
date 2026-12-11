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

load("@bazel_skylib//rules:build_test.bzl", "build_test")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "component",
    "dependable_element",
    "sphinx_module",
    "unit",
    "unit_design",
)
load("//lib:artifacts.bzl", "html_link_test", "verdict_output_test")

# TL3: rendered unit and component pages of real dependable_element sites.

# ============================================================================
# Units whose designs share file names
# ============================================================================

# Regression fixture: two units whose designs both ship a "class_diagram.puml"
# and a "design.rst". Each unit stages under its own label path, so the two
# must not collide; checked by :unit_same_puml_rendered_test.
unit_design(
    name = "same_puml_unit_a_design",
    static = [
        "//lib:fixtures/unit_same_puml/unit_a/class_diagram.puml",
        "//lib:fixtures/unit_same_puml/unit_a/design.rst",
    ],
)

unit_design(
    name = "same_puml_unit_b_design",
    static = [
        "//lib:fixtures/unit_same_puml/unit_b/class_diagram.puml",
        "//lib:fixtures/unit_same_puml/unit_b/design.rst",
    ],
)

unit(
    name = "same_puml_unit_a",
    testonly = True,
    maturity = "development",
    tests = [],
    unit_design = [":same_puml_unit_a_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

unit(
    name = "same_puml_unit_b",
    testonly = True,
    maturity = "development",
    tests = [],
    unit_design = [":same_puml_unit_b_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "same_puml_component",
    testonly = True,
    components = [
        ":same_puml_unit_a",
        ":same_puml_unit_b",
    ],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

dependable_element(
    name = "same_puml_dep_lib",
    testonly = True,
    architectural_design = [],
    components = [],
    dependability_analysis = [],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
)

# Built with -W below, so its content must not cause Sphinx warnings.
dependable_element(
    name = "same_puml_example_lib",
    testonly = True,
    architectural_design = [],
    components = [":same_puml_component"],
    dependability_analysis = [],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [":same_puml_dep_lib"],
)

# Each unit page shows its own diagram; no design fragment becomes a page.
sh_test(
    name = "unit_same_puml_rendered_test",
    srcs = ["check_unit_design_render.sh"],
    args = [
        "$(rootpath :same_puml_example_lib_doc)",
        "units/_main/artifacts/unit/same_puml_unit_a:unit_a",
        "units/_main/artifacts/unit/same_puml_unit_b:unit_b",
    ],
    data = [":same_puml_example_lib_doc"],
)

html_link_test(
    name = "unit_same_puml_links_test",
    doc = ":same_puml_example_lib_doc",
)

# The sources of :same_puml_example_lib_doc, built with warnings as errors.
sphinx_module(
    name = "same_puml_example_lib_strict_doc",
    testonly = True,
    srcs = [":same_puml_example_lib_index"],
    extra_opts = [
        "-W",
        "--keep-going",
    ],
    index = ":same_puml_example_lib_index",
    sphinx_tags = ["score_standalone"],
    deps = [":same_puml_dep_lib_doc"],
)

build_test(
    name = "same_puml_strict_docs_build",
    targets = [":same_puml_example_lib_strict_doc"],
)

# A dependable_element embedded into a foreign Sphinx tree, as docs/sphinx in a
# consuming repo does, must keep every component -> unit link and unit diagram
# working.
sphinx_module(
    name = "embed_host_doc",
    testonly = True,
    srcs = ["embed_host/index.rst"],
    # The element has `deps`, whose HTML this site does not contain.
    docs_library_deps = [":same_puml_example_lib"],
    extra_opts = [
        "-W",
        "--keep-going",
    ],
    index = "embed_host/index.rst",
    strip_prefix = "artifacts/unit/embed_host/",
)

html_link_test(
    name = "embed_host_links_test",
    doc = ":embed_host_doc",
    forbid = ["*_doc/index.html"],
)

sh_test(
    name = "embedded_dependable_element_rendered_test",
    srcs = ["check_unit_design_render.sh"],
    args = [
        "$(rootpath :embed_host_doc)",
        "docs/sphinx/same_puml_example_lib/units/_main/artifacts/unit/same_puml_unit_a:unit_a",
        "docs/sphinx/same_puml_example_lib/units/_main/artifacts/unit/same_puml_unit_b:unit_b",
    ],
    data = [":embed_host_doc"],
)

# The deprecated spelling: the _rst library, embedded under <name>_index/.
sphinx_module(
    name = "embed_host_legacy_doc",
    testonly = True,
    srcs = ["embed_host_legacy/index.rst"],
    docs_library_deps = [":same_puml_example_lib_rst"],
    extra_opts = [
        "-W",
        "--keep-going",
    ],
    index = "embed_host_legacy/index.rst",
    strip_prefix = "artifacts/unit/embed_host_legacy/",
)

html_link_test(
    name = "embed_host_legacy_links_test",
    doc = ":embed_host_legacy_doc",
    forbid = ["*_doc/index.html"],
)

# ============================================================================
# Same-named targets from different packages
# ============================================================================

# Two components named "dup_comp" from different packages (each wrapping its own
# "dup_unit") stage and render under their own label paths; only design_name
# tells them apart in the architecture diagram.
architectural_design(
    name = "arch_design_same_name_components",
    static = ["same_name_targets/components_overview.puml"],
)

dependable_element(
    name = "same_name_components_lib",
    testonly = True,
    architectural_design = [":arch_design_same_name_components"],
    components = [
        "//artifacts/unit/same_name_targets/pkg_a:dup_comp",
        "//artifacts/unit/same_name_targets/pkg_b:dup_comp",
    ],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

sh_test(
    name = "same_name_components_rendered_test",
    srcs = ["//lib:check_pages_exist.sh"],
    args = [
        "$(rootpath :same_name_components_lib_doc)",
        "components/_main/artifacts/unit/same_name_targets/pkg_a/dup_comp/index.html",
        "components/_main/artifacts/unit/same_name_targets/pkg_b/dup_comp/index.html",
        "units/_main/artifacts/unit/same_name_targets/pkg_a/dup_unit/index.html",
        "units/_main/artifacts/unit/same_name_targets/pkg_b/dup_unit/index.html",
    ],
    data = [":same_name_components_lib_doc"],
)

verdict_output_test(
    name = "same_name_components_validation_test",
    src = ":same_name_components_lib",
    forbidden = "Verification.FAILED",
)
