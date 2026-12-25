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
"""Link labels and ``arch-ref`` texts in PlantUML source; no Sphinx."""

from __future__ import annotations

import re

_ARCH_REF_TEXT_RE = re.compile(r"arch-ref\s")
# Only at the start of a line: PlantUML counts no lines from an indented one.
_START_RE = re.compile(r"^@start", re.MULTILINE)


def split_message_label(line: str) -> tuple[str, str] | None:
    """Split a sequence message line into ``(prefix, label)`` at the first colon outside quotes."""
    in_quotes = False
    for position, char in enumerate(line):
        if char == '"':
            in_quotes = not in_quotes
        elif char == ":" and not in_quotes:
            return line[: position + 1], line[position + 1 :].strip()
    return None


def _after_template_arguments(text: str) -> str | None:
    """Strip one balanced leading template argument list, if present."""
    if not text.startswith("<"):
        return text
    delimiters: list[str] = []
    closing = {"<": ">", "(": ")", "[": "]", "{": "}"}
    quote: str | None = None
    escaped = False
    for position, char in enumerate(text):
        if quote is not None:
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == quote:
                quote = None
            continue
        if char in "\"'":
            quote = char
        elif char in "<>" and delimiters and delimiters[-1] != ">":
            continue
        elif char in closing:
            delimiters.append(closing[char])
        elif char in ">)]}":
            if not delimiters or char != delimiters.pop():
                return None
            if not delimiters:
                return text[position + 1 :].lstrip()
    return None


def names_method(label: str, method: str) -> bool:
    """Match the terminal callable name, ignoring qualification and template arguments."""
    if not method:
        return False
    remaining = label.removeprefix("::").lstrip()
    while remaining:
        # Match operators before scanning qualifiers in their conversion type.
        if remaining.startswith(method):
            rest = _after_template_arguments(remaining[len(method) :].lstrip())
            if rest is not None and (not rest or rest.startswith("(")):
                return True
        qualifier = re.match(r"[A-Za-z_]\w*", remaining)
        if qualifier is None:
            return False
        rest = _after_template_arguments(remaining[qualifier.end() :].lstrip())
        if rest is None or not rest.startswith("::"):
            return False
        remaining = rest[2:].lstrip()
    return False


def start_line(uml: str) -> int:
    """Return the 1-based line of the ``@start…`` PlantUML counts its lines from, or 0 without one."""
    uml = uml.removeprefix("\ufeff")
    match = _START_RE.search(uml)
    return uml.count("\n", 0, match.start()) + 1 if match else 0


def linked_label(url: str, label: str, tooltip: str | None = None) -> str:
    """Return *label* as PlantUML link text."""
    tooltip_text = f"{{{tooltip}}}" if tooltip else ""
    return f"[[{url}{tooltip_text} {label}]]"


def _is_arch_ref_text(text: str) -> bool:
    return _ARCH_REF_TEXT_RE.match(text) is not None and "[[" not in text and "]]" not in text


def link_ref_text(uml: str, line: int, url: str) -> str:
    """Return *uml* with the ``arch-ref`` text of the ``ref over`` fragment starting on 1-based *line* linked.

    The text follows the colon (``ref over A : arch-ref x``) or, in the multi-line form,
    is the next non-empty line.  The line stays unchanged unless it starts a ``ref over``
    fragment whose text is an ``arch-ref`` without a link yet (guard against a stale links file).
    """
    lines = uml.split("\n")
    if not 1 <= line <= len(lines) or not lines[line - 1].lstrip().lower().startswith("ref over"):
        return uml
    split = split_message_label(lines[line - 1])
    if split is not None:
        prefix, label = split
        if not _is_arch_ref_text(label):
            return uml
        lines[line - 1] = f"{prefix} {linked_label(url, label)}"
        return "\n".join(lines)
    following = line
    while following < len(lines) and not lines[following].strip():
        following += 1
    if following >= len(lines) or not _is_arch_ref_text(lines[following].strip()):
        return uml
    text = lines[following]
    indent = text[: len(text) - len(text.lstrip())]
    lines[following] = f"{indent}{linked_label(url, text.strip())}"
    return "\n".join(lines)
