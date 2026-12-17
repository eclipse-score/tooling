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

"""Library staging for the pinned SysML toolkit."""

load("@aspect_bazel_lib//lib:copy_to_directory.bzl", "copy_to_directory_bin_action")

SYSMLV2_ACTION_ENV = {
    "SYSMLV2_AMBIENT": "off",
    "SYSMLV2_CACHE_DIR": "/dev/null/sysmlv2",
}

SysmlLibraryInfo = provider(
    doc = "Library sources and their prepared toolkit snapshot.",
    fields = {
        "library": "Staged library directory.",
        "snapshot": "Prepared snapshot directory beside the library.",
        "srcs": "Depset of source library files.",
    },
)

def _sysmlv2_library_impl(ctx):
    source_sets = [depset(ctx.files._standard_library)]
    for source in ctx.attr.srcs:
        if SysmlLibraryInfo in source:
            source_sets.append(source[SysmlLibraryInfo].srcs)
        else:
            source_sets.append(source[DefaultInfo].files)
    srcs = depset(transitive = source_sets)
    library = ctx.actions.declare_directory(ctx.label.name + "/lib")
    snapshot = ctx.actions.declare_directory(ctx.label.name + "/prepared")
    copy_to_directory_bin_action(
        ctx = ctx,
        name = ctx.label.name,
        dst = library,
        copy_to_directory_bin = ctx.toolchains["@aspect_bazel_lib//lib:copy_to_directory_toolchain_type"].copy_to_directory_info.bin,
        files = srcs.to_list(),
        root_paths = [],
        include_external_repositories = ["**"],
        hardlink = "off",
    )
    ctx.actions.run(
        executable = ctx.executable._sysmlv2,
        arguments = ["prepare", "--quiet", "--lib", library.path, "--out", snapshot.path],
        inputs = [library],
        outputs = [snapshot],
        env = SYSMLV2_ACTION_ENV,
        mnemonic = "SysmlPrepare",
        progress_message = "Preparing SysML library: {}".format(ctx.label),
    )
    return [
        DefaultInfo(
            files = depset([library]),
            runfiles = ctx.runfiles(files = [library, snapshot]),
        ),
        SysmlLibraryInfo(
            library = library,
            snapshot = snapshot,
            srcs = srcs,
        ),
    ]

sysmlv2_library = rule(
    implementation = _sysmlv2_library_impl,
    doc = "Prepares the pinned standard library plus project extensions for the CLI's --lib option.",
    toolchains = ["@aspect_bazel_lib//lib:copy_to_directory_toolchain_type"],
    attrs = {
        "_standard_library": attr.label(
            default = Label("@sysmlv2_stdlib//:standard_library"),
        ),
        "_sysmlv2": attr.label(
            default = Label("@sysmlv2_hub//tools/sysmlv2"),
            executable = True,
            cfg = "exec",
        ),
        "srcs": attr.label_list(
            allow_files = [".sysml", ".kerml"],
            doc = "Additional files, filegroups, or sysmlv2_library targets; their sources are merged with the complete standard library.",
        ),
    },
)
