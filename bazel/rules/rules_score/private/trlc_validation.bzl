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

"""Validate TRLC provider contents using rules_score test targets."""

load("@trlc//:trlc.bzl", "TrlcProviderInfo", "trlc_requirements_test")

def _trlc_provider_files_impl(ctx):
    trlc_files = []
    for target in ctx.attr.providers:
        info = target[TrlcProviderInfo]
        trlc_files.extend([info.spec, info.reqs, info.deps])
    return [DefaultInfo(files = depset(transitive = trlc_files))]

_trlc_provider_files = rule(
    implementation = _trlc_provider_files_impl,
    attrs = {
        "providers": attr.label_list(
            mandatory = True,
            providers = [TrlcProviderInfo],
        ),
    },
)

def trlc_provider_validation_test(name, providers, **kwargs):
    """Run `trlc --verify` over the TRLC files of provider targets.

    Args:
        name: Name of the test target.
        providers: Targets providing TrlcProviderInfo.
        **kwargs: Passed to the test; `tags` and the compatibility attributes
            also apply to the helper target that collects the files.
    """
    inputs_name = name + "_inputs"
    inputs_kwargs = {
        attr: kwargs[attr]
        for attr in ("tags", "compatible_with", "restricted_to", "target_compatible_with")
        if attr in kwargs
    }
    _trlc_provider_files(
        name = inputs_name,
        providers = providers,
        testonly = True,
        **inputs_kwargs
    )
    trlc_requirements_test(
        name = name,
        reqs = [":" + inputs_name],
        **kwargs
    )
