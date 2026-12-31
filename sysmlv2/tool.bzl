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

"""Library staging and architecture conversion for the pinned SysML toolkit."""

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
    if ctx.attr.include_score_vocabulary:
        source_sets.append(depset(ctx.files._score_vocabulary))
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
        "include_score_vocabulary": attr.bool(
            default = False,
            doc = "Includes the bundled SCORE architecture vocabulary; inherited transitively by libraries using this target in srcs.",
        ),
        "_score_vocabulary": attr.label(
            default = Label("//sysmlv2:score_architecture.sysml"),
            allow_single_file = [".sysml"],
        ),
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

def _sysmlv2_architecture_impl(ctx):
    component_design = depset(ctx.files.component_design).to_list()
    api_design = depset(ctx.files.api_design).to_list()
    srcs = depset(component_design + api_design).to_list()
    if not srcs:
        fail("component_design or api_design must contain at least one SysML or KerML file")
    for src in srcs:
        if src.extension not in ["sysml", "kerml"]:
            fail("Design inputs must contain only .sysml or .kerml files, got {}".format(src.short_path))
    library = ctx.attr.library[SysmlLibraryInfo]
    outputs = []
    groups = {}
    default_outputs = []
    args = ctx.actions.args()
    args.add_all(component_design, before_each = "--component-design")
    args.add_all(api_design, before_each = "--api-design")
    args.add("--library", library.library.path)
    comd = ctx.actions.declare_file(ctx.label.name + "/arch_design.comd") if component_design else None
    api_design_output = ctx.actions.declare_file(ctx.label.name + "/api_design.clsd") if api_design else None
    args.add("--output-dir", (comd if comd else api_design_output).dirname)
    if component_design:
        metamodel = ctx.actions.declare_file(ctx.label.name + "/arch_design.json")
        outputs.extend([comd, metamodel])
        default_outputs.append(comd)
        groups["arch_design"] = depset([comd])
        groups["component_metamodel"] = depset([metamodel])
    if api_design:
        api_json = ctx.actions.declare_file(ctx.label.name + "/api_design.json")
        outputs.extend([api_design_output, api_json])
        default_outputs.append(api_design_output)
        groups["api_design"] = depset([api_design_output])
        groups["api_metamodel"] = depset([api_json])
    ctx.actions.run(
        executable = ctx.executable._adapter,
        arguments = [args],
        inputs = srcs + [library.library, library.snapshot],
        outputs = outputs,
        env = SYSMLV2_ACTION_ENV,
        mnemonic = "SysmlArchitecture",
        progress_message = "Converting SysML architecture: {}".format(ctx.label),
    )
    return [
        DefaultInfo(files = depset(default_outputs)),
        OutputGroupInfo(**groups),
    ]

sysmlv2_architecture = rule(
    implementation = _sysmlv2_architecture_impl,
    doc = "Resolves both design groups together and projects their component and class views independently.",
    attrs = {
        "_adapter": attr.label(
            default = Label("//sysmlv2:architecture_adapter"),
            executable = True,
            cfg = "exec",
        ),
        "library": attr.label(
            mandatory = True,
            providers = [SysmlLibraryInfo],
            doc = "A sysmlv2_library target containing the SCORE vocabulary.",
        ),
        "component_design": attr.label_list(
            allow_files = [".sysml", ".kerml"],
            doc = "Files or filegroups supplying component mapping entry points.",
        ),
        "api_design": attr.label_list(
            allow_files = [".sysml", ".kerml"],
            doc = "Files or filegroups supplying API mapping entry points.",
        ),
    },
)
