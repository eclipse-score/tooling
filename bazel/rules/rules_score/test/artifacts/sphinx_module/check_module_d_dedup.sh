#!/bin/bash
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

# Usage: check_module_d_dedup.sh <merged html dir> <diamond dep path> <dep path>...
#
# The diamond dependency must be merged exactly once, flat, at its label path,
# and not nested under any of the given intermediate dependencies.

html_dir="$1"
diamond="$2"
shift 2

if [[ ! -d "${html_dir}" ]]; then
    echo "Error: Directory not found: ${html_dir}" >&2
    exit 1
fi

if [[ ! -f "${html_dir}/${diamond}/index.html" ]]; then
    echo "Error: Expected flat ${html_dir}/${diamond}/index.html not found" >&2
    exit 1
fi

for dep in "$@"; do
    if [[ ! -f "${html_dir}/${dep}/index.html" ]]; then
        echo "Error: Expected ${html_dir}/${dep}/index.html not found" >&2
        exit 1
    fi
    if [[ -d "${html_dir}/${dep}/${diamond}" ]]; then
        echo "Error: ${diamond} was duplicated, nested under ${dep}/" >&2
        exit 1
    fi
done

echo "✓ ${diamond} appears exactly once, flat, in the merged output"
