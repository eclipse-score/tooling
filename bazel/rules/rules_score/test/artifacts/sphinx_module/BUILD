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
load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "sphinx_module")

# TL3: needs resolution and HTML merging of real Sphinx builds.

# module_a -> module_b -> module_c -> module_d, module_a -> module_c,
# module_b -> module_d: module_d is a diamond dependency reachable only
# transitively and must be merged into module_a's site once.
sphinx_module(
    name = "module_d_lib",
    srcs = glob(["module_d/*.rst"]),
    index = "module_d/index.rst",
)

sphinx_module(
    name = "module_c_lib",
    srcs = glob(["module_c/*.rst"]),
    index = "module_c/index.rst",
    deps = [":module_d_lib"],
)

sphinx_module(
    name = "module_b_lib",
    srcs = glob(["module_b/*.rst"]),
    index = "module_b/index.rst",
    deps = [
        ":module_c_lib",
        ":module_d_lib",
    ],
)

sphinx_module(
    name = "module_a_lib",
    srcs = glob(["module_a/*.rst"]),
    index = "module_a/index.rst",
    deps = [
        ":module_b_lib",
        ":module_c_lib",
    ],
)

# module_e references a need of module_d, reachable only via module_b.
sphinx_module(
    name = "module_e_lib",
    srcs = glob(["module_e/*.rst"]),
    index = "module_e/index.rst",
    deps = [":module_b_lib"],
)

# Direct and two-hop need references resolve.
sh_test(
    name = "no_unknown_needs_test",
    srcs = ["check_unknown_needs.sh"],
    args = [
        "$(rootpath :module_a_lib)",
        "$(rootpath :module_e_lib)",
    ],
    data = [
        ":module_a_lib",
        ":module_e_lib",
    ],
)

sh_test(
    name = "module_d_dedup_test",
    srcs = ["check_module_d_dedup.sh"],
    args = [
        "$(rootpath :module_a_lib)",
        "_main/artifacts/sphinx_module/module_d_lib",
        "_main/artifacts/sphinx_module/module_b_lib",
        "_main/artifacts/sphinx_module/module_c_lib",
    ],
    data = [":module_a_lib"],
)

# Same-named dependency modules from different packages each land at their
# own label path.
sphinx_module(
    name = "same_name_modules_lib",
    testonly = True,
    srcs = ["same_name_modules/index.rst"],
    index = "same_name_modules/index.rst",
    deps = [
        "//artifacts/sphinx_module/same_name_modules/pkg_a:dup_lib",
        "//artifacts/sphinx_module/same_name_modules/pkg_b:dup_lib",
    ],
)

sh_test(
    name = "same_name_modules_test",
    srcs = ["check_same_name_modules.sh"],
    args = [
        "$(rootpath :same_name_modules_lib)",
        "_main/artifacts/sphinx_module/same_name_modules",
    ],
    data = [":same_name_modules_lib"],
)
