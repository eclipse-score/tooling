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

``puml_cli`` generates TRLC records from PlantUML diagrams; each carries the
``diagram`` and ``line`` of its source. ``lobster-trlc`` locates those items in
the generated file, which does not exist outside the Bazel output tree. This
tool rewrites their location to ``<diagram>:<line>``.
"""

from __future__ import annotations

import argparse
import logging
from pathlib import Path

from lobster.common.errors import LOBSTER_Error, Message_Handler
from lobster.common.io import lobster_read, lobster_write
from lobster.common.items import Activity, Implementation, Requirement
from lobster.common.location import File_Reference
from tool_logging import add_log_level_argument, configure_logging
from trlc.errors import Message_Handler as TrlcMessageHandler
from trlc.trlc import Source_Manager

GENERATOR = "lobster_relocate"

logger = logging.getLogger(__name__)


def read_origins(trlc_files: list[str], generated_path: str) -> dict[str, tuple[str, int]]:
    """Map each record of a generated TRLC file to the ``(diagram, line)`` it came from.

    Args:
        trlc_files: The generated file with the model and the files it imports.
        generated_path: Path of the generated TRLC file, as registered in ``trlc_files``.

    Returns:
        ``package.Record`` mapped to its origin; records without ``diagram`` and ``line`` are left out.

    Raises:
        SystemExit: If the TRLC files do not parse.
    """
    manager = Source_Manager(TrlcMessageHandler(brief=True), lint_mode=False)
    for path in dict.fromkeys(trlc_files):
        manager.register_file(path)
    symbols = manager.process()
    if symbols is None:
        raise SystemExit(f"Failed to parse the TRLC files of {generated_path}.")

    origins: dict[str, tuple[str, int]] = {}
    for record in symbols.iter_record_objects():
        if record.location.file_name != generated_path:
            continue
        diagram, line = record.field.get("diagram"), record.field.get("line")
        if diagram is not None and line is not None:
            origins[f"{record.n_package.name}.{record.name}"] = (
                diagram.to_python_object(),
                line.to_python_object(),
            )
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
            logger.warning("No diagram and line for '%s' in %s", item.name, generated_path)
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
        "--trlc",
        nargs="+",
        required=True,
        help="TRLC files that lobster-trlc read: the generated file, its model and the files it imports.",
    )
    parser.add_argument(
        "--source",
        action="append",
        default=[],
        metavar="NAME=PATH",
        help="Path of the diagram an origin names by NAME (can be repeated).",
    )
    add_log_level_argument(parser)
    args = parser.parse_args()
    configure_logging(args.log_level)

    sources = dict(entry.split("=", 1) for entry in args.source)
    loaded: dict[str, Activity | Implementation | Requirement] = {}
    try:
        lobster_read(Message_Handler(), args.input, "relocated", loaded)
    except (OSError, LOBSTER_Error) as e:
        raise SystemExit(f"Failed to parse lobster file {args.input}: {e}") from e

    items = [item for item in loaded.values() if isinstance(item, Requirement)]
    if len(items) != len(loaded):
        raise SystemExit(f"Lobster file {args.input} holds items that are not requirements.")
    moved = relocate(items, args.generated, read_origins(args.trlc, args.generated), sources)
    logger.info("Relocated %d of %d item(s)", moved, len(items))

    output_path = Path(args.output)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    with open(output_path, "w", encoding="utf-8") as f:
        lobster_write(f, Requirement, GENERATOR, items)


if __name__ == "__main__":
    main()
