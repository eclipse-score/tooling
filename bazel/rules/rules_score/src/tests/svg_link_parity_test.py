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
"""Parity of the two ways `clickable_plantuml` links: in the drawn SVG and in the source.

Each link is made both ways on every fixture diagram, and the two must reach the same
element or label. They may differ for element links in three ways:

* several elements carry the alias: `url of` picks one, the SVG way none, or the one
  whose full name it is;
* `url of` draws a new element for the alias;
* `url of` misses nested classes, packages and ports by their short name.
"""

import os
import re
import shlex
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

from clickable_plantuml import _hide_window_end_markers, _inject_links_into_uml, _link_message_label
from diagram_render import prepare
from plantuml_process import PlantumlPipe, pipe_input
from puml_source import link_ref_text, split_message_label, start_line
from puml_svg_links import link_call, link_element, link_refs
from python.runfiles import Runfiles
from sphinx_conf_helpers import check_graphviz_dot, resolve_graphviz_dot, resolve_plantuml_command

_AMBIGUOUS = 2  # namesakes that PlantUML cannot tell apart by a short alias
_KINDS = ("entity", "cluster", "participant")
_SVG = "{http://www.w3.org/2000/svg}"
_URL = "linked"
_METHOD_RE = re.compile(r"([A-Za-z_]\w*)\s*(\(|$)")


def _normalise(name: str) -> str:
    return name.replace("::", ".").replace("..", ".").strip(".")


def _names(root: ET.Element) -> set[str]:
    """The qualified names of the elements of a drawn diagram."""
    return {
        name
        for group in root.iter(f"{_SVG}g")
        if (name := group.get("data-qualified-name")) and group.get("class", "").split(" ")[0] in _KINDS
    }


def _linked_elements(root: ET.Element) -> set[str]:
    found: set[str] = set()

    def walk(element: ET.Element, name: str | None) -> None:
        name = element.get("data-qualified-name") or name
        if element.tag == f"{_SVG}a" and element.get("href") == _URL and name:
            found.add(_normalise(name))
        for child in element:
            walk(child, name)

    walk(root, None)
    return found


def _linked_labels(root: ET.Element) -> list[str]:
    return [
        "".join(text.text or "" for text in anchor.iter(f"{_SVG}text")).replace("\xa0", " ")
        for anchor in root.iter(f"{_SVG}a")
        if anchor.get("href") == _URL
    ]


class TestParity(unittest.TestCase):
    maxDiff = None

    @classmethod
    def setUpClass(cls) -> None:
        runfiles = Runfiles.Create()
        assert runfiles is not None
        resolve = runfiles.Rlocation

        def rlocations(variable: str) -> list[str]:
            return [str(resolve(path)) for path in os.environ[variable].split()]

        os.environ["PLANTUML_BIN"] = next(p for p in rlocations("PLANTUML_RLOCATIONS") if not p.endswith(".jar"))
        os.environ["GRAPHVIZ_DOT"] = rlocations("GRAPHVIZ_DOT_RLOCATION")[0]
        dot = resolve_graphviz_dot()
        assert dot is not None
        check_graphviz_dot(dot)
        command = resolve_plantuml_command(graphviz_dot_path=dot)
        assert command is not None
        cls.pipe = PlantumlPipe([*shlex.split(command), "-charset", "utf-8", "-nometadata"])
        cls.addClassCleanup(cls.pipe.close)

        # As `DiagramRender` draws them: (source path, source, drawn SVG).
        cls.diagrams = []
        for path in sorted(rlocations("PARITY_DIAGRAMS")):
            if not path.endswith(".puml"):
                continue
            uml = Path(path).read_text(encoding="utf-8-sig")
            svg = cls.draw(prepare(uml), path)
            if svg is not None:
                cls.diagrams.append((path, uml, svg))

    @classmethod
    def draw(cls, uml: str, path: str) -> bytes | None:
        """The SVG of *uml*, or None where PlantUML rejects it."""
        if pipe_input(uml) is None:
            return None
        result = cls.pipe.render(uml, os.path.dirname(path) or tempfile.gettempdir())
        return None if result is None or result[1] is not None else result[0]

    def _fresh(self, svg: bytes) -> ET.Element:
        root = ET.fromstring(svg)
        link_refs(root, {})
        return root

    def test_element_links(self) -> None:
        differences = []
        compared = 0
        for path, uml, svg in self.diagrams:
            names = _names(ET.fromstring(svg))
            for alias in sorted({a for name in names for a in (name, re.split(r"\.\.|::|\.", name)[-1]) if a}):
                injected = self.draw(_hide_window_end_markers(_inject_links_into_uml(uml, {alias: _URL})), path)
                if injected is None:
                    continue
                theirs = _linked_elements(ET.fromstring(injected))
                root = self._fresh(svg)
                mine = _linked_elements(root) if link_element(root, alias, _URL) else set()
                compared += bool(mine or theirs)
                if not theirs or mine == theirs or not theirs <= {_normalise(n) for n in names}:
                    continue
                wanted = _normalise(alias)
                namesakes = [n for n in names if _normalise(n) == wanted or _normalise(n).endswith("." + wanted)]
                if len(namesakes) < _AMBIGUOUS or mine not in (set(), {wanted}):
                    differences.append(f"{path}: {alias}: SVG {mine}, source {theirs}")

        self.assertEqual(differences, [])
        self.assertGreater(compared, 500)

    def test_call_links(self) -> None:
        differences = []
        compared = 0
        for path, uml, svg in self.diagrams:
            if ET.fromstring(svg).get("data-diagram-type") != "SEQUENCE":
                continue
            for number, line in enumerate(uml.split("\n"), 1):
                split = split_message_label(line)
                match = split and re.search(r"->|<-", split[0]) and _METHOD_RE.match(split[1])
                if not match:
                    continue
                linked = _link_message_label(uml, number, match[1], _URL, None)
                injected = self.draw(_hide_window_end_markers(linked), path) if linked != uml else None
                if injected is None:
                    continue
                root = self._fresh(svg)
                link_call(root, number, match[1], _URL, start_line=start_line(uml))
                compared += 1
                mine, theirs = _linked_labels(root), _linked_labels(ET.fromstring(injected))
                if mine != theirs:
                    differences.append(f"{path}:{number}: SVG {mine}, source {theirs}")

        self.assertEqual(differences, [])
        self.assertGreater(compared, 50)

    def test_arch_ref_links(self) -> None:
        differences = []
        compared = 0
        for path, uml, svg in self.diagrams:
            for number in range(1, uml.count("\n") + 2):
                linked = link_ref_text(uml, number, _URL)
                injected = self.draw(_hide_window_end_markers(linked), path) if linked != uml else None
                if injected is None:
                    continue
                root = ET.fromstring(svg)
                unmatched = link_refs(root, {number: _URL})
                compared += 1
                mine, theirs = _linked_labels(root), _linked_labels(ET.fromstring(injected))
                if unmatched or mine != theirs:
                    differences.append(f"{path}:{number}: SVG {mine}, source {theirs}")

        self.assertEqual(differences, [])
        self.assertGreater(compared, 3)


if __name__ == "__main__":
    unittest.main()
