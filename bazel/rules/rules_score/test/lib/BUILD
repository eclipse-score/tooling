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

package(default_visibility = ["//visibility:public"])

exports_files(
    glob([
        "fixtures/*",
        "fixtures/trace/*",
        "fixtures/unit_same_puml/*/*",
    ]) + [
        "check_pages_exist.sh",
        "html_link_check.py",
        "check_no_args.sh",
        "check_verdict_output.sh",
        "check_verdict_result.sh",
    ],
)

py_library(
    name = "html_link_check",
    testonly = True,
    srcs = ["html_link_check.py"],
    imports = ["."],
)
