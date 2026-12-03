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

"""Subrule converting Sphinx-Needs ``needs.json`` files to LOBSTER items.

Counterpart of ``subrule_lobster_trlc``: the resulting ``.lobster`` file holds
the same kind of requirement items, so it can be passed on wherever a
``lobster-trlc`` output is expected.
"""

def _lobster_sphinx_needs_impl(ctx, needs_files, need_type, satisfied_by, rst_basename, title, source_root, _lobster_sphinx_needs, _config):
    lobster_file = ctx.actions.declare_file(ctx.label.name + "_needs.lobster")
    rst_file = ctx.actions.declare_file(rst_basename)

    args = ctx.actions.args()
    args.add("--config", _config)
    args.add("--need-type", need_type)
    if satisfied_by:
        args.add("--satisfied-by", satisfied_by)
    args.add("--out", lobster_file)
    args.add("--rst-out", rst_file)
    args.add("--title", title)
    args.add("--source-root", source_root)
    args.add_all(needs_files)

    ctx.actions.run(
        executable = _lobster_sphinx_needs,
        inputs = needs_files + [_config],
        outputs = [lobster_file, rst_file],
        arguments = [args],
        mnemonic = "LobsterSphinxNeeds",
        progress_message = "lobster-sphinx-needs %s" % lobster_file.short_path,
    )
    return lobster_file, rst_file

subrule_lobster_sphinx_needs = subrule(
    implementation = _lobster_sphinx_needs_impl,
    attrs = {
        "_lobster_sphinx_needs": attr.label(
            default = Label("//bazel/rules/rules_score:lobster_sphinx_needs"),
            executable = True,
            cfg = "exec",
        ),
        "_config": attr.label(
            default = Label("//bazel/rules/rules_score/lobster/config:sphinx_needs_config"),
            allow_single_file = True,
        ),
    },
)
