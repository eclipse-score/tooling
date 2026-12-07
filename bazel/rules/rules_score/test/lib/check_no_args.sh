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

# Usage: check_no_args.sh [item...]
#
# Fails if any item is given; used to report findings collected at loading time.

if [[ $# -gt 0 ]]; then
    echo "Error: unexpected items:" >&2
    printf '  %s\n' "$@" >&2
    exit 1
fi
