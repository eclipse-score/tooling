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

load("@rules_python//python:defs.bzl", "py_library")

filegroup(
    name = "readme_md",
    srcs = ["README.md"],
    visibility = ["//visibility:public"],
)

filegroup(
    name = "doc_assets",
    srcs = glob(["docs/assets/*.puml"]),
    visibility = ["//visibility:public"],
)

py_library(
    name = "puml_source",
    srcs = ["puml_source.py"],
    imports = ["."],
    visibility = ["//visibility:public"],
)

py_library(
    name = "clickable_plantuml",
    srcs = [
        "clickable_plantuml.py",
        "puml_svg_links.py",
    ],
    imports = ["."],
    visibility = ["//visibility:public"],
    deps = [":puml_source"],
)
