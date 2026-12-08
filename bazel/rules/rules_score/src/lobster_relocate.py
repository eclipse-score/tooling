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
"""Point lobster items of generated TRLC back at the source they came from.

``puml_cli`` generates TRLC records from PlantUML diagrams and writes a
``// <diagram>:<line>`` comment above each record. ``lobster-trlc`` locates
those items in the generated file, which does not exist outside the Bazel
output tree. This tool rewrites their location to ``<diagram>:<line>``.
"""

from __future__ import annotations

import argparse
import logging
import re
from pathlib import Path

from lobster.common.errors import LOBSTER_Error, Message_Handler
from lobster.common.io import lobster_read, lobster_write
from lobster.common.items import Requirement
from lobster.common.location import File_Reference

GENERATOR = "lobster_relocate"

_PACKAGE = re.compile(r"^package\s+(\w+)")
_ORIGIN = re.compile(r"^// (.+):(\d+)$")
_RECORD = re.compile(r"^\S+\s+(\w+)\s*\{")

logger = logging.getLogger(__name__)

_LEVEL_MAP = {
    "error": logging.ERROR,
    "warn": logging.WARNING,
    "info": logging.INFO,
    "debug": logging.DEBUG,
}


def read_origins(trlc_path: str) -> dict[str, tuple[str, int]]:
    """Map each record of a generated TRLC file to the ``(diagram, line)`` it came from.

    Args:
        trlc_path: Path of the generated TRLC file.

    Returns:
        ``package.Record`` mapped to its origin; records without an origin comment are left out.
    """
    package = ""
    origin: tuple[str, int] | None = None
    origins: dict[str, tuple[str, int]] = {}
    for line in Path(trlc_path).read_text(encoding="utf-8").splitlines():
        if match := _PACKAGE.match(line):
            package = match.group(1)
        elif match := _ORIGIN.match(line):
            origin = (match.group(1), int(match.group(2)))
        elif (match := _RECORD.match(line)) and origin:
            origins[f"{package}.{match.group(1)}"] = origin
            origin = None
        else:
            origin = None
    return origins


def relocate(
    items: list[Requirement],
    generated_path: str,
    origins: dict[str, tuple[str, int]],
    sources: dict[str, str],
) -> int:
    """Move the location of every item found in the generated file to its origin.

    Args:
        items: Lobster items; modified in place.
        generated_path: Location file name of the items to move.
        origins: Result of :func:`read_origins`.
        sources: Diagram path by diagram name, for origins named by basename only.

    Returns:
        Number of items moved.
    """
    moved = 0
    for item in items:
        location = item.location
        if not isinstance(location, File_Reference) or location.filename != generated_path:
            continue
        origin = origins.get(item.name)
        if origin is None:
            logger.warning("No origin comment for '%s' in %s", item.name, generated_path)
            continue
        diagram, line = origin
        item.location = File_Reference(sources.get(diagram, diagram), line)
        moved += 1
    if items and not moved:
        logger.warning("No item is located in %s; nothing relocated", generated_path)
    return moved


def main() -> None:
    """Entry point for the lobster relocation tool."""
    parser = argparse.ArgumentParser(description="Point lobster items of generated TRLC at their diagram source.")
    parser.add_argument("--input", required=True, help="Lobster file written by lobster-trlc.")
    parser.add_argument("--output", required=True, help="Output .lobster file path.")
    parser.add_argument("--generated", required=True, help="Generated TRLC file, as named in the item locations.")
    parser.add_argument(
        "--source",
        action="append",
        default=[],
        metavar="NAME=PATH",
        help="Path of the diagram an origin names by NAME (can be repeated).",
    )
    parser.add_argument(
        "--log-level",
        choices=list(_LEVEL_MAP),
        default="warn",
        dest="log_level",
        help="Log level for tool output (default: warn).",
    )
    args = parser.parse_args()
    logging.basicConfig(level=_LEVEL_MAP[args.log_level], format="%(levelname)s: %(message)s")

    sources = dict(entry.split("=", 1) for entry in args.source)
    loaded: dict[str, Requirement] = {}
    try:
        lobster_read(Message_Handler(), args.input, "relocated", loaded)
    except (OSError, LOBSTER_Error) as e:
        raise SystemExit(f"Failed to parse lobster file {args.input}: {e}") from e

    items = list(loaded.values())
    moved = relocate(items, args.generated, read_origins(args.generated), sources)
    logger.info("Relocated %d of %d item(s)", moved, len(items))

    output_path = Path(args.output)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    with open(output_path, "w", encoding="utf-8") as f:
        lobster_write(f, Requirement, GENERATOR, items)


if __name__ == "__main__":
    main()
