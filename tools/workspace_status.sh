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

# --workspace_status_command: what source links of stamped builds point at.
set -euo pipefail

commit="$(git rev-parse HEAD)"
# Path of the Bazel workspace inside the Git repository, empty at its root.
prefix="$(git rev-parse --show-prefix)"

echo "STABLE_GIT_COMMIT ${commit}"
echo "STABLE_GIT_PREFIX ${prefix}"
