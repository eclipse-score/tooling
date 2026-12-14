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
"""Draw the diagrams of one view to SVG, without links; Sphinx adds those.

The files of the view are linked into a tree laid out as in the docs tree, so `!include`
resolves as it does in Sphinx. A diagram that cannot be drawn ahead gets an empty SVG, and
Sphinx draws it. One PlantUML rejects fails the action.
"""

import argparse
import json
import os
import posixpath
import re
import shlex
import sys
import tempfile
from collections.abc import Mapping, Sequence
from pathlib import Path

from plantuml_process import PlantumlPipe, pipe_input
from puml_source import link_ref_text
from sphinx_conf_helpers import check_graphviz_dot, resolve_graphviz_dot, resolve_plantuml_command

# Without the line break: the line stays, so later line numbers keep their meaning.
_WINDOW_END_RE = re.compile(
    r"^[ \t]*ref[ \t]+over[ \t]+[^:\n]+:[ \t]*score-window-end[ \t]*$", re.MULTILINE | re.IGNORECASE
)
# Draws something else in Sphinx than here: files or the clock outside the action's inputs.
_NOT_DRAWN_AHEAD = re.compile(
    r"<img\b|%load_\w+|%file_exists|%date|%now|%getenv|%random|!import|!includeurl|(?:!include\w*|\bfrom)\s+https?://"
)
_INCLUDE_RE = re.compile(r"^[ \t]*!include\w*[ \t]+([^\s!]+)", re.MULTILINE)


def prepare(uml: str) -> str:
    """Mark the `arch-ref` texts with their line and blank the window-end markers."""
    for line, text in enumerate(uml.split("\n"), 1):
        if text.lstrip().lower().startswith("ref over"):
            uml = link_ref_text(uml, line, f"#score-ref-{line}")
    return _WINDOW_END_RE.sub("", uml)


def _read(path: str) -> str:
    return Path(path).read_text(encoding="utf-8-sig")


def _drawn_by_sphinx(uml: str, path: str, files: Mapping[str, str], seen: set[str]) -> bool:
    """Whether *uml* at *path* of the docs tree, or a file it includes, is drawn differently by Sphinx."""
    if _NOT_DRAWN_AHEAD.search(uml):
        return True
    for reference in _INCLUDE_RE.findall(uml):
        included = posixpath.normpath(posixpath.join(posixpath.dirname(path), reference))
        if included in files and included not in seen:
            seen.add(included)
            if _drawn_by_sphinx(_read(files[included]), included, files, seen):
                return True
    return False


def _link_tree(files: Mapping[str, str], tree: str) -> None:
    for path, source in files.items():
        link = Path(tree, path)
        link.parent.mkdir(parents=True, exist_ok=True)
        link.symlink_to(os.path.abspath(source))


def render(diagrams: Sequence[Mapping[str, str]], files: Mapping[str, str], command: Sequence[str]) -> None:
    """Write the SVG of each diagram.

    Args:
        diagrams: Per diagram the `path` in the docs tree, the `source` path of the file and the
            `svg` output path.
        files: Source path of each file a diagram may `!include`, by its path in the docs tree;
            holds the diagrams.
        command: PlantUML command with absolute paths.
    """
    with tempfile.TemporaryDirectory() as tree:
        _link_tree(files, tree)
        pipe = PlantumlPipe(command)
        try:
            for diagram in diagrams:
                uml = prepare(_read(diagram["source"]))
                svg = b""
                if pipe_input(uml) is not None and not _drawn_by_sphinx(uml, diagram["path"], files, {diagram["path"]}):
                    svg = pipe.render(uml, os.path.dirname(os.path.join(tree, diagram["path"])))
                    if svg is None:
                        raise SystemExit(f"{diagram['source']}: {pipe.messages}")
                    if pipe.messages:
                        print(f"{diagram['source']}: {pipe.messages}", file=sys.stderr)
                Path(diagram["svg"]).write_bytes(svg)
        finally:
            pipe.close()


def main(argv: Sequence[str] | None = None) -> None:
    """Run render() on the spec file named in *argv*."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("spec", type=Path, help="JSON file: the `diagrams` and `files` of render()")
    spec = json.loads(parser.parse_args(argv).spec.read_text(encoding="utf-8"))
    dot = resolve_graphviz_dot()
    check_graphviz_dot(dot)
    command = shlex.split(resolve_plantuml_command(graphviz_dot_path=dot))
    # `-charset` as sphinxcontrib-plantuml calls it; no metadata, so no copy of the source.
    render(spec["diagrams"], spec["files"], [*command, "-charset", "utf-8", "-nometadata"])


if __name__ == "__main__":
    main()
