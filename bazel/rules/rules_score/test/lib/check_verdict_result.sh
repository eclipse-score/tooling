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
set -uo pipefail

# Usage: check_verdict_result.sh <pass|fail> <expected regex> <verdict test executable>
#
# Runs a verdict test and fails unless its exit status is the expected one and
# its output matches the regex.

expect="$1"
pattern="$2"
shift 2

output="$("$@" 2>&1)"
rc=$?

if [[ "${expect}" == "pass" && ${rc} -ne 0 ]] || [[ "${expect}" == "fail" && ${rc} -eq 0 ]]; then
    echo "Error: verdict test exited with ${rc}, expected it to ${expect}:" >&2
    echo "${output}" >&2
    exit 1
fi

if ! grep -qE "${pattern}" <<<"${output}"; then
    echo "Error: verdict output does not match '${pattern}':" >&2
    echo "${output}" >&2
    exit 1
fi

echo "✓ verdict ${expect}ed with output matching '${pattern}'"
