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

"""Fetches the official 2026-10 standard libraries without the full repository."""

_BASE_URL = "https://raw.githubusercontent.com/Systems-Modeling/SysML-v2-Release/15e8a465123a86a928d0021febdcaddcd8294679/"

_PACKAGES = [
    (
        "Kernel_Data_Type_Library-1.1.0-dev.20261001.kpar",
        "Kernel Libraries/Kernel Data Type Library",
        "4f9905625efc365f4e43baf9038514ba41d93ebc222afd47a663f37c41214b00",
    ),
    (
        "Kernel_Function_Library-1.1.0-dev.20261001.kpar",
        "Kernel Libraries/Kernel Function Library",
        "18746d224dc72e7142d2854ffd548ecd5bd0e830a90d11b52246cbc0f538aaea",
    ),
    (
        "Kernel_Semantic_Library-1.1.0-dev.20261001.kpar",
        "Kernel Libraries/Kernel Semantic Library",
        "1e0726093686a9eac0a27e585babfbd763ff58b85e0e75970ecef0ab82fbda17",
    ),
    (
        "SysML_Analysis_Library-2.1.0-dev.20261001.kpar",
        "Domain Libraries/Analysis",
        "e6347ed684eef84dc77e5ed5a06f91f16701bcf518a4b28d772a8bb939a623dc",
    ),
    (
        "SysML_Cause_and_Effect_Library-2.1.0-dev.20261001.kpar",
        "Domain Libraries/Cause and Effect",
        "58ef8e80f6e2f3204a1e420d0909cd2bc66efa3a35b8c9f378e71a9a682b15fc",
    ),
    (
        "SysML_Geometry_Library-2.1.0-dev.20261001.kpar",
        "Domain Libraries/Geometry",
        "f82f9a71a4c2ea2bd2f3a2c232e0887a5eea494669c6f9880698e1c37fda89e5",
    ),
    (
        "SysML_Metadata_Library-2.1.0-dev.20261001.kpar",
        "Domain Libraries/Metadata",
        "aafa9ba2443d81b43f40bb6466eb48615cf6a7b1d96b29d84d507cabbf9ea0a0",
    ),
    (
        "SysML_Quantities_and_Units_Library-2.1.0-dev.20261001.kpar",
        "Domain Libraries/Quantities and Units",
        "e18075fe8b478c92ac8f5d5c559d1cefc69893c79d879d35ef6b7b79b4545219",
    ),
    (
        "SysML_Requirement_Derivation_Library-2.1.0-dev.20261001.kpar",
        "Domain Libraries/Requirement Derivation",
        "3ef0a3fb069f783e9b8b5a5ad254c7db0e883be2b1ca06440147689447bf4a51",
    ),
    (
        "SysML_Systems_Library-2.1.0-dev.20261001.kpar",
        "Systems Library",
        "220841dddf442702ecd72a305b364e7cd6adfc85f58aa678d78bb77823855819",
    ),
]

def _sysmlv2_stdlib_impl(rctx):
    for package, directory, sha256 in _PACKAGES:
        rctx.download_and_extract(
            url = _BASE_URL + "sysml.library.kpar/" + package,
            output = "sysml.library/" + directory,
            sha256 = sha256,
            type = "zip",
        )
    rctx.download(
        url = _BASE_URL + "LICENSE",
        output = "LICENSE",
        sha256 = "0becf16567beb77fa252b7664631dd177c8f9a1889e48995b45379c7130e5303",
    )
    rctx.template("BUILD.bazel", rctx.attr._build_file)

sysmlv2_stdlib = repository_rule(
    implementation = _sysmlv2_stdlib_impl,
    attrs = {
        "_build_file": attr.label(
            default = Label("//sysmlv2:stdlib.BUILD.bazel"),
            allow_single_file = True,
        ),
    },
    doc = "Downloads pinned EPL-2.0 library packages and preserves their source layout and license.",
)
