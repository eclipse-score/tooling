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
    "dependable_element",
)

# TL3: rendered `!include`s of architectural designs, observed through a
# dependable_element.

exports_files(["includes/dynamic/main_seq.puml"])

# ============================================================================
# `!include` fragments
# ============================================================================

# A dynamic diagram `!include`s a `.iuml` fragment (no @startuml) of its view.
# The fragment is staged beside the diagram, without a wrapper page of its own,
# and PlantUML draws it into the diagram; see :includes_rendered_test.
architectural_design(
    name = "arch_design_includes_example",
    dynamic = [
        "includes/dynamic/main_seq.puml",
        "includes/dynamic/sub/frag.iuml",
    ],
    # The fixture is not checked against a component diagram.
    maturity = "development",
)

dependable_element(
    name = "includes_example_lib",
    testonly = True,
    architectural_design = [":arch_design_includes_example"],
    components = [],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
)

sh_test(
    name = "includes_rendered_test",
    srcs = ["check_include_render.sh"],
    args = [
        "$(rootpath :includes_example_lib_doc)",
        "local_call",
        "included_call",
        "included_return",
        "local_return",
    ],
    data = [":includes_example_lib_doc"],
)

# The fragments live in a package below the target's and include each other:
# `frags/a.iuml` includes `b.iuml`, both staged beside `main.puml`.
dependable_element(
    name = "includes_nested_lib",
    testonly = True,
    architectural_design = ["//artifacts/architectural_design/includes/nested:arch_design_includes_nested"],
    components = [],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
)

sh_test(
    name = "includes_nested_rendered_test",
    srcs = ["check_include_render.sh"],
    args = [
        "$(rootpath :includes_nested_lib_doc)",
        "nested_main_call",
        "a_call",
        "b_return",
    ],
    data = [":includes_nested_lib_doc"],
)

# A view mixes diagrams of this and another repository, each with a fragment
# of its own repository. The other repository's files stage below
# `_repos/external_repo_unit/`, so their `!include` and the authored page's
# `.. uml::` resolve.
architectural_design(
    name = "arch_design_includes_other_repo",
    dynamic = [
        "includes/dynamic/main_seq.puml",
        "includes/dynamic/sub/frag.iuml",
        "@external_repo_unit//:design/frags/remote_frag.iuml",
        "@external_repo_unit//:design/seq/remote_seq.puml",
        "@external_repo_unit//:design/seq/remote_seq.rst",
    ],
    # The fixture is not checked against a component diagram.
    maturity = "development",
)

dependable_element(
    name = "includes_other_repo_lib",
    testonly = True,
    architectural_design = [":arch_design_includes_other_repo"],
    components = [],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
)

sh_test(
    name = "includes_other_repo_rendered_test",
    srcs = ["check_include_render.sh"],
    args = [
        "$(rootpath :includes_other_repo_lib_doc)",
        "remote_call",
        "remote_included_return",
    ],
    data = [":includes_other_repo_lib_doc"],
)

sh_test(
    name = "includes_other_repo_local_rendered_test",
    srcs = ["check_include_render.sh"],
    args = [
        "$(rootpath :includes_other_repo_lib_doc)",
        "local_call",
        "included_call",
    ],
    data = [":includes_other_repo_lib_doc"],
)

# A fragment listed in two views reaches each parser action once; the parser
# rejects a duplicate `--include-file`.
architectural_design(
    name = "arch_design_includes_shared_repro",
    dynamic = [
        "includes/dynamic/main_seq.puml",
        "includes/dynamic/sub/frag.iuml",
    ],
    internal_api = ["includes/dynamic/sub/frag.iuml"],
    # The fixture is not checked against a component diagram.
    maturity = "development",
    tags = ["manual"],
)

build_test(
    name = "includes_shared_build_test",
    targets = [":arch_design_includes_shared_repro"],
)
