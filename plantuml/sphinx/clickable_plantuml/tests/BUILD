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
load("@pip_rules_score//:requirements.bzl", "requirement")
load("@score_tooling//python_basics:defs.bzl", "score_py_pytest")

score_py_pytest(
    name = "test_clickable_plantuml",
    srcs = ["test_clickable_plantuml.py"],
    deps = [
        "//plantuml/sphinx/clickable_plantuml",
        requirement("docutils"),
        requirement("sphinx"),
    ],
)

score_py_pytest(
    name = "test_puml_svg_links",
    srcs = ["test_puml_svg_links.py"],
    deps = [
        "//plantuml/sphinx/clickable_plantuml",
        requirement("docutils"),
        requirement("sphinx"),
    ],
)

score_py_pytest(
    name = "test_drawn_diagrams",
    srcs = ["test_drawn_diagrams.py"],
    data = ["//bazel/rules/rules_score/private:diagram_svgs.bzl"],
    env = {"DIAGRAM_SVGS_BZL": "$(rootpath //bazel/rules/rules_score/private:diagram_svgs.bzl)"},
    deps = [
        "//plantuml/sphinx/clickable_plantuml",
        requirement("sphinx"),
        requirement("sphinxcontrib-plantuml"),
    ],
)
