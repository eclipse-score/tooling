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
"""RST requirement directive to TRLC converter."""

import argparse
import logging
import re
import sys
from pathlib import Path
from typing import Any, NamedTuple

_LEVEL_MAP = {
    "error": logging.ERROR,
    "warn": logging.WARNING,
    "info": logging.INFO,
    "debug": logging.DEBUG,
}

DIRECTIVE_TO_TRLC: dict[str, str] = {
    "assumed_system_req": "ScoreReq.AssumedSystemReq",
    "feat_req": "ScoreReq.FeatReq",
    "comp_req": "ScoreReq.CompReq",
    "aou_req": "ScoreReq.AoU",
}

SAFETY_MAP: dict[str, str] = {
    "QM": "ScoreReq.Asil.QM",
    "ASIL_A": "ScoreReq.Asil.A",
    "ASIL_B": "ScoreReq.Asil.B",
    "ASIL_C": "ScoreReq.Asil.C",
    "ASIL_D": "ScoreReq.Asil.D",
}

_REF_FIELDS = ("satisfies", "derived_from")
_ALLOWED_RST_ATTRS: frozenset[str] = frozenset(
    {"id", "safety", "satisfies", "derived_from", "rationale", "version"},
)
_ASSUMED_SYSTEM_REQ_TYPES = {"ScoreReq.AssumedSystemReq"}
_DEFAULT_SAFETY = "QM"
_DEFAULT_VERSION = "1"
_DEFAULT_REF_PACKAGE = "TODO_PACKAGE"
_IMPORTS = ["ScoreReq"]

_RE_MARKUP = re.compile(r"\*\*?(.*?)\*\*?")
_RE_DIRECTIVE = re.compile(r"^\.\.\s+([\w]+)::\s*(.*)")
_RE_FIELD = re.compile(r"^\s+:([\w]+):\s*(.*)")
_RE_REF = re.compile(r"(?P<id>[A-Za-z_]\w*)\s*(?P<filter>\[.*\])?")
_RE_FILTER_VERSION = re.compile(r"\bversion\s*==\s*(\d+)")

_TRLC_HEADER = """\
/********************************************************************************
 * Copyright (c) 2026 Contributors to the Eclipse Foundation
 *
 * See the NOTICE file(s) distributed with this work for additional
 * information regarding copyright ownership.
 *
 * This program and the accompanying materials are made available under the
 * terms of the Apache License Version 2.0 which is available at
 * https://www.apache.org/licenses/LICENSE-2.0
 *
 * SPDX-License-Identifier: Apache-2.0
 ********************************************************************************/"""


def _collect_fields(lines: list[str], i: int) -> tuple[dict[str, str], int]:
    fields: dict[str, str] = {}
    current_field = None
    field_indent = 0
    while i < len(lines):
        match = _RE_FIELD.match(lines[i])
        if match:
            current_field = match.group(1)
            field_indent = len(lines[i]) - len(lines[i].lstrip())
            fields[current_field] = match.group(2).strip()
            i += 1
        elif not lines[i].strip():
            return fields, i + 1
        elif current_field and len(lines[i]) - len(lines[i].lstrip()) > field_indent:
            fields[current_field] = " ".join(filter(None, (fields[current_field], lines[i].strip())))
            i += 1
        else:
            return fields, i
    return fields, i


def _collect_body(lines: list[str], i: int) -> tuple[str, int]:
    body_parts: list[str] = []
    while i < len(lines):
        line = lines[i]
        if line and not line[0].isspace():
            break
        if not line.strip():
            next_line = next((lines[j] for j in range(i + 1, len(lines)) if lines[j].strip()), "")
            if not next_line or not next_line[0].isspace():
                return " ".join(part for part in body_parts if part), i + 1
        body_parts.append(line.strip())
        i += 1
    return " ".join(part for part in body_parts if part), i


def _escape(text: str) -> str:
    return text.replace("\\", "\\\\").replace('"', '\\"')


def _split_top_level(value: str, sep: str = ",") -> list[str]:
    parts: list[str] = []
    current: list[str] = []
    depth = 0
    for char in value:
        if char == "[":
            depth += 1
        elif char == "]":
            depth = max(depth - 1, 0)
        if char == sep and depth == 0:
            parts.append("".join(current))
            current = []
        else:
            current.append(char)
    parts.append("".join(current))
    return parts


class _Ref(NamedTuple):
    id: str
    version: str


def _parse_ref(name: str, field: str, raw: str) -> _Ref:
    match = _RE_REF.fullmatch(raw)
    if not match:
        raise ValueError(f"'{name}': invalid reference '{raw}' in ':{field}:'")
    version = _RE_FILTER_VERSION.search(match.group("filter") or "")
    return _Ref(match.group("id"), version.group(1) if version else _DEFAULT_VERSION)


def _collect_refs(name: str, fields: dict[str, str]) -> list[_Ref]:
    return [
        _parse_ref(name, field, raw.strip())
        for field in _REF_FIELDS
        for raw in _split_top_level(fields.get(field, ""))
        if raw.strip()
    ]


def _record_name(item: dict[str, Any]) -> str:
    return item["fields"].get("id") or re.sub(r"\W+", "_", item["title"]).strip("_")


def parse_directives(content: str) -> list[dict[str, Any]]:
    """Parse the supported requirement directives from RST ``content``."""
    results: list[dict[str, Any]] = []
    lines = content.splitlines()
    i = 0
    while i < len(lines):
        match = _RE_DIRECTIVE.match(lines[i])
        if not match or match.group(1) not in DIRECTIVE_TO_TRLC:
            i += 1
            continue

        directive, title = match.group(1), match.group(2).strip()
        i += 1
        while i < len(lines) and lines[i].strip() and lines[i][0].isspace() and not _RE_FIELD.match(lines[i]):
            title += " " + lines[i].strip()
            i += 1

        fields, i = _collect_fields(lines, i)
        raw_body, i = _collect_body(lines, i)
        body = _RE_MARKUP.sub(r"\1", raw_body).strip()
        results.append({"directive": directive, "title": title, "fields": fields, "body": body})
    return results


def render_trlc(directives: list[dict[str, Any]], package: str, ref_package: str) -> str:
    """Render parsed ``directives`` as a TRLC file of ``package``."""
    refs_by_record = [_collect_refs(_record_name(item), item["fields"]) for item in directives]
    imports = list(_IMPORTS)
    if any(refs_by_record) and ref_package and ref_package != _DEFAULT_REF_PACKAGE and ref_package not in imports:
        imports.append(ref_package)
    lines_out = [_TRLC_HEADER, f"package {package}", "", *[f"import {name}" for name in imports], ""]

    for item, refs in zip(directives, refs_by_record, strict=True):
        fields = item["fields"]
        trlc_type = DIRECTIVE_TO_TRLC[item["directive"]]
        name = _record_name(item)
        safety = SAFETY_MAP.get(fields.get("safety", _DEFAULT_SAFETY).upper(), SAFETY_MAP[_DEFAULT_SAFETY])
        description = _escape(item["body"] or item["title"])
        lines_out.extend(
            [
                f"{trlc_type} {name} {{",
                f'    description = "{description}"',
                f"    safety      = {safety}",
            ],
        )
        if refs:
            ref_list = ", ".join(f"{ref_package}.{ref.id}@{ref.version}" for ref in refs)
            lines_out.append(f"    derived_from = [{ref_list}]")
        if trlc_type in _ASSUMED_SYSTEM_REQ_TYPES:
            rationale = fields.get("rationale", "TODO: add rationale")
            lines_out.append(f'    rationale   = "{_escape(rationale)}"')
        lines_out.extend([f"    version     = {fields.get('version', _DEFAULT_VERSION)}", "}\n"])
    return "\n".join(lines_out)


def convert(
    input_path: Path,
    output_path: Path,
    *,
    package: str | None = None,
    ref_package: str | None = None,
) -> int:
    """Convert the RST requirements in ``input_path`` to a TRLC file at ``output_path``."""
    pkg = package or "".join(word.capitalize() for word in re.split(r"[_\-\s]+", input_path.stem))
    directives = parse_directives(input_path.read_text(encoding="utf-8"))
    if not directives:
        logging.warning("no supported requirement directives found in %s", input_path)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(
        render_trlc(directives, pkg, ref_package or _DEFAULT_REF_PACKAGE),
        encoding="utf-8",
    )
    return len(directives)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="RST to TRLC converter")
    parser.add_argument("input_file", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--package", default=None)
    parser.add_argument("--ref-package", default=None)
    parser.add_argument("--log-level", choices=["error", "warn", "info", "debug"], default="warn", dest="log_level")
    args = parser.parse_args()
    logging.basicConfig(level=_LEVEL_MAP[args.log_level], format="%(levelname)s: %(message)s")
    if not args.input_file.exists():
        sys.exit(f"ERROR: file not found: {args.input_file}")
    try:
        record_count = convert(args.input_file, args.output, package=args.package, ref_package=args.ref_package)
    except ValueError as error:
        sys.exit(f"ERROR: {args.input_file}: {error}")
    logging.info("%s -> %s  (%d record(s))", args.input_file, args.output, record_count)
