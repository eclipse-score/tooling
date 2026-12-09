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

"""Deprecated compatibility macro converting RST requirement directives to TRLC."""

load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")

def _rst_to_trlc_impl(ctx):
    outs = []
    for i, src in enumerate(ctx.files.srcs):
        out = ctx.actions.declare_file("{}/{}/{}.trlc".format(ctx.label.name, i, src.basename.removesuffix(".rst")))
        outs.append(out)

        args = ctx.actions.args()
        args.add(src.path)
        args.add("--output", out)
        if ctx.attr.ref_package:
            args.add("--ref-package", ctx.attr.ref_package)
        if ctx.attr.package:
            args.add("--package", ctx.attr.package)
        args.add("--log-level", get_log_level(ctx))

        ctx.actions.run(
            executable = ctx.executable._converter,
            inputs = [src],
            outputs = [out],
            arguments = [args],
            mnemonic = "RstToTrlc",
            progress_message = "Converting %s to TRLC" % src.short_path,
        )

    return [DefaultInfo(files = depset(outs))]

_rst_to_trlc_rule = rule(
    implementation = _rst_to_trlc_impl,
    doc = "Converts legacy RST requirement directives to TRLC files.",
    attrs = dict(
        {
            "srcs": attr.label_list(
                allow_files = [".rst"],
                mandatory = True,
                doc = "RST files containing supported requirement directives.",
            ),
            "_converter": attr.label(
                default = Label("//bazel/rules/rules_score:rst_to_trlc"),
                executable = True,
                allow_files = True,
                cfg = "exec",
            ),
            "ref_package": attr.string(
                default = "",
                doc = "TRLC package of records referenced by the source files.",
            ),
            "package": attr.string(
                default = "",
                doc = "TRLC package of generated files.",
            ),
        },
        **VERBOSITY_ATTR
    ),
)

def rst_to_trlc(name, srcs, ref_package = "", package = "", **kwargs):
    """Deprecated; use Sphinx-Needs requirements and the *_spn macros instead.

    Retained for compatibility until the next major release.

    Args:
        name: {type}`str` Target name.
        srcs: {type}`list[label]` RST files containing requirement directives.
        ref_package: {type}`str` TRLC package of referenced records.
        package: {type}`str` TRLC package for generated records.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))

    # Keep the migration warning visible to callers.
    # buildifier: disable=print
    print("WARNING: rst_to_trlc is deprecated and will be removed in the next major release; use Sphinx-Needs and *_spn macros.")
    _rst_to_trlc_rule(
        name = name,
        srcs = srcs,
        ref_package = ref_package,
        package = package,
        **kwargs
    )
