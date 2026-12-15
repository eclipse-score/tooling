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

"""Source links of the LOBSTER RST report, pointing at the commit of a stamped build."""

load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")

def _stamp_setting_impl(ctx):
    return [BuildSettingInfo(value = ctx.attr.enabled)]

stamp_setting = rule(
    implementation = _stamp_setting_impl,
    doc = "Makes --stamp readable for rules.",
    attrs = {"enabled": attr.bool(mandatory = True)},
)

SOURCE_LINK_ATTRS = {
    "_repository_url": attr.label(default = Label("//bazel/rules/rules_score:repository_url")),
    "_stamped": attr.label(default = Label("//tools/lobster_rst_report:stamped")),
}

def add_source_link_args(ctx, args):
    """Adds the source link options of lobster-rst-report in a stamped build.

    Args:
        ctx: Context of a rule with SOURCE_LINK_ATTRS.
        args: Args of the lobster-rst-report action.

    Returns:
        The additional action inputs.
    """
    repository_url = ctx.attr._repository_url[BuildSettingInfo].value
    if not repository_url or not ctx.attr._stamped[BuildSettingInfo].value:
        return []
    args.add("--repository-url", repository_url)
    args.add("--status-file", ctx.info_file)
    return [ctx.info_file]
