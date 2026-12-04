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

# Usage: check_unit_test_items.sh <lobster report.json> <expected count> [level name]
#
# Asserts the level (default "Unit Test") lists `<expected count>` distinct items, each once.

python3 - "$@" <<'PY'
import json
import sys

path, expected = sys.argv[1], int(sys.argv[2])
level_name = sys.argv[3] if len(sys.argv) > 3 else "Unit Test"
with open(path) as f:
    levels = json.load(f)["levels"]
tags = [item["tag"] for level in levels if level["name"] == level_name for item in level["items"]]
if len(tags) != expected or len(set(tags)) != len(tags):
    print(f"Error: expected {expected} distinct {level_name} items, got {tags}", file=sys.stderr)
    sys.exit(1)
PY

echo "ok"
