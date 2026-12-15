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

# Usage: check_clickable_render.sh <html dir rootpath> <page relative to html dir> <link suffix>
# The diagram embedded in <page> must link to an existing page and anchor ending in <link suffix>.
html_dir="${TEST_SRCDIR}/${TEST_WORKSPACE}/$1"
page="${html_dir}/$2"
link_suffix="$3"

fail() {
    echo "Error: $*" >&2
    exit 1
}

[[ -f "${page}" ]] || fail "missing ${page}"

# `score-*` is drawn by Bazel, `plantuml-*` by Sphinx.
svg_ref="$(grep -oE '_images/(score|plantuml)-[0-9a-f]*\.svg' "${page}" | head -1 || true)"
[[ -n "${svg_ref}" ]] || fail "${page} embeds no rendered diagram"

href="$(grep -oE "xlink:href=\"[^\"]*${link_suffix}\"" "${html_dir}/${svg_ref}" | head -1 || true)"
[[ -n "${href}" ]] || fail "diagram ${svg_ref} has no link ending in '${link_suffix}'"
href="${href#xlink:href=\"}"
href="${href%\"}"

# The link is relative to the directory of the embedded image.
target="${html_dir}/_images/${href%%#*}"
[[ -f "${target}" ]] || fail "link ${href} leads to missing ${target}"
grep -q "id=\"${href#*#}\"" "${target}" || fail "${target} has no anchor '${href#*#}'"

echo "✓ diagram links to ${href}"
