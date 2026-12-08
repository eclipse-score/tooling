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

# Usage: check_verdict_output.sh <verdict test executable> <forbidden regex>
#
# Runs a development dependable element's verdict test, which only warns on
# findings, and fails if it exits non-zero or its output matches the forbidden
# pattern.

output="$("$1" 2>&1)" || {
    echo "Error: verdict test '$1' failed:" >&2
    echo "${output}" >&2
    exit 1
}

if grep -qE "$2" <<<"${output}"; then
    echo "Error: verdict output matches '$2':" >&2
    echo "${output}" >&2
    exit 1
fi

echo "✓ verdict output does not match '$2'"
