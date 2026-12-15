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

"""Generate a lobster architecture item from component requirements.

Extracts requirement tags from component requirement .lobster files and
produces an architecture.lobster file with a single item representing the
component. The item references all component requirements allocated to this
component through Bazel (via TRLC).

Usage:
    python arch_to_reqs_from_lobster.py \\
        --component-name my_component \
        --req-lobster comp_reqs_1.lobster comp_reqs_2.lobster \
        --output architecture.lobster
"""

import argparse
from pathlib import Path

from lobster.common.errors import LOBSTER_Error, Message_Handler
from lobster.common.io import lobster_read, lobster_write
from lobster.common.items import Implementation, Tracing_Tag
from lobster.common.location import File_Reference


def parse_args() -> argparse.Namespace:
    """Parse the command line."""
    parser = argparse.ArgumentParser(description="Generate architecture lobster item for a component")
    parser.add_argument(
        "--component-name",
        required=True,
        help="Name of the component Bazel target (e.g. my_component)",
    )
    parser.add_argument(
        "--req-lobster",
        nargs="+",
        required=True,
        help="Component requirement .lobster files to extract requirement tags from",
    )
    parser.add_argument(
        "--build-file",
        required=True,
        help="Workspace-relative path to the BUILD file defining this component (e.g. examples/seooc/BUILD)",
    )
    parser.add_argument(
        "--output",
        required=True,
        help="Path for the generated architecture .lobster file",
    )
    return parser.parse_args()


def extract_requirement_tags(lobster_files: list[str]) -> list[Tracing_Tag]:
    """Extract the requirement tags of .lobster files.

    Args:
        lobster_files: Paths to requirement .lobster files.

    Returns:
        Unique requirement tags, sorted by their text (e.g. "req SampleComponent.REQ_COMP_001").
    """
    tags: dict[str, Tracing_Tag] = {}
    for path in lobster_files:
        items: dict = {}
        try:
            lobster_read(Message_Handler(), path, "Component Requirements", items)
        except (OSError, LOBSTER_Error) as e:
            raise SystemExit(f"Failed to parse {path}: {e}") from e
        tags.update((str(item.tag), item.tag) for item in items.values())
    return [tags[key] for key in sorted(tags)]


def build_architecture_item(
    component_name: str,
    build_file: str,
    requirement_tags: list[Tracing_Tag],
) -> Implementation:
    """Build the single implementation item representing the component.

    The item references all component requirement tags, reflecting the
    Bazel-level structural allocation.

    Args:
        component_name: Workspace-qualified label of the component (e.g. //pkg:name).
        build_file: Workspace-relative path to the BUILD file (e.g. examples/seooc/BUILD).
        requirement_tags: Requirement tags to reference.
    """
    item = Implementation(
        tag=Tracing_Tag("arch", component_name),
        location=File_Reference(build_file, 1),
        language="Bazel",
        kind="Architecture",
        name=component_name,
    )
    for tag in requirement_tags:
        item.add_tracing_target(tag)
    return item


def main() -> None:
    """Write the architecture lobster item of a component."""
    args = parse_args()
    req_tags = extract_requirement_tags(args.req_lobster)
    if not req_tags:
        message = (
            f"error: no requirement tags found in {args.req_lobster}; "
            "cannot generate an Architecture item with no requirement links"
        )
        raise SystemExit(message)
    item = build_architecture_item(args.component_name, args.build_file, req_tags)
    with Path(args.output).open("w", encoding="utf-8") as output:
        lobster_write(output, Implementation, "score_arch_to_lobster", [item])


if __name__ == "__main__":
    main()
