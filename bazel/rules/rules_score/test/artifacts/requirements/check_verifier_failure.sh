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

expected_text="$1"
expected_error="$2"
shift 2

if output="$("$@" 2>&1)"; then
    echo "Expected verifier to fail" >&2
    exit 1
fi

if [[ "$output" != *"$expected_text"* || "$output" != *"$expected_error"* ]]; then
    echo "Unexpected verifier output: $output" >&2
    exit 1
fi
