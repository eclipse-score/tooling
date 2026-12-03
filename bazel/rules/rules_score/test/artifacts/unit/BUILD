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
load("//lib:artifacts.bzl", "output_file")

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
    name = "same_puml_example_lib",
    testonly = True,
    architectural_design = [],
    components = [":same_puml_component"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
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

# A dependable_element embedded into a foreign Sphinx tree through its _rst
# library, as docs/sphinx in a consuming repo does, must keep every
# component -> unit link and unit diagram working. Not built with -W: the
# test toolchain's theme rejects options set by the docs-as-code bundle.
sphinx_module(
    name = "embed_host_doc",
    testonly = True,
    srcs = ["embed_host/index.rst"],
    docs_library_deps = [":same_puml_example_lib_rst"],
    index = "embed_host/index.rst",
    strip_prefix = "artifacts/unit/embed_host/",
)

sh_test(
    name = "embedded_dependable_element_rendered_test",
    srcs = ["check_unit_design_render.sh"],
    args = [
        "$(rootpath :embed_host_doc)",
        "docs/sphinx/same_puml_example_lib_index/units/_main/artifacts/unit/same_puml_unit_a:unit_a",
        "docs/sphinx/same_puml_example_lib_index/units/_main/artifacts/unit/same_puml_unit_b:unit_b",
    ],
    data = [":embed_host_doc"],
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

output_file(
    name = "same_name_components_validation_log",
    src = ":same_name_components_lib_index",
    output_group = "debug",
    suffix = "dependable_element.artifacts_unit.same_name_components_lib_index.log",
)

sh_test(
    name = "same_name_components_validation_test",
    srcs = ["//lib:check_validation_passes.sh"],
    args = ["$(rootpath :same_name_components_validation_log)"],
    data = [":same_name_components_validation_log"],
)
