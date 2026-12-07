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

"""Helpers for collecting and deduplicating rule inputs."""

def unique_by_label(targets):
    """Returns first occurrence of each target label, preserving input order."""
    seen = {}
    unique = []
    for target in targets:
        if target.label not in seen:
            seen[target.label] = True
            unique.append(target)
    return unique

def merge_file_lists_by_name(dst, src):
    """Merges source file lists into destination lists keyed by name, without duplicates."""
    for name, files in src.items():
        merged = dst.setdefault(name, [])
        for file in files:
            if file not in merged:
                merged.append(file)
    return dst
