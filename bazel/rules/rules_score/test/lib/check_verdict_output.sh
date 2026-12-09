#!/usr/bin/env bash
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
set -euo pipefail

# Usage: check_verdict_output.sh <verdict test executable> <forbidden regex> [--allow-failure]
#
# Runs a verdict test and fails if its output matches the forbidden pattern.
# Without --allow-failure it also fails on a non-zero exit, which suits
# development dependable elements whose verdict only warns on findings.

allow_failure="${3:-}"

output="$("$1" 2>&1)" || {
    if [[ "${allow_failure}" != "--allow-failure" ]]; then
        echo "Error: verdict test '$1' failed:" >&2
        echo "${output}" >&2
        exit 1
    fi
}

if grep -qE "$2" <<<"${output}"; then
    echo "Error: verdict output matches '$2':" >&2
    echo "${output}" >&2
    exit 1
fi

echo "✓ verdict output does not match '$2'"
