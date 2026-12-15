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
"""Sphinx builds with drawn SVGs. The PlantUML command fails: nothing is drawn by Sphinx."""

from __future__ import annotations

import io
import json
import os
import re
from pathlib import Path

import clickable_plantuml
from sphinx.application import Sphinx
from sphinx.util.docutils import docutils_namespace

_SVG = (
    '<svg xmlns="http://www.w3.org/2000/svg" style="width:10px;height:20px;"><g>'
    '<g class="entity" data-qualified-name="Proxy"><rect/></g>'
    '<g class="message" data-source-line="2"><text>Get()</text></g>'
    '<a href="#card" title="#card"><text>card</text></a>'
    "</g></svg>"
)
_PUML = "' header\n@startuml\nProxy\nProxy -> Proxy : Get()\n@enduml\n"
_DETAIL = "@startuml\nA -> B\n@enduml\n"


def _write(root: Path, files: dict[str, str]) -> None:
    for name, content in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(content, encoding="utf-8")


def _stage(root: Path, origin: Path) -> None:
    """Replace the diagrams and SVGs of *root* by symlinks, as Bazel stages them."""
    for path in sorted(root.rglob("*.puml*")):
        moved = origin / path.name
        origin.mkdir(exist_ok=True)
        path.rename(moved)
        path.symlink_to(moved)


def _build(root: Path, command: str = "false", parallel: int = 1, output_format: str = "svg_obj") -> str:
    """Build *root* and return the warnings."""
    warnings = io.StringIO()
    with docutils_namespace():
        app = Sphinx(
            root,
            root,
            root / "out",
            root / "doctrees",
            "html",
            confoverrides={
                "extensions": ["sphinxcontrib.plantuml", "clickable_plantuml"],
                "plantuml": command,
                "score_plantuml_command": "false",
                "plantuml_output_format": output_format,
                "numfig": True,
            },
            status=io.StringIO(),
            warning=warnings,
            parallel=parallel,
        )
        app.build()
    return warnings.getvalue()


def _project(
    root: Path, element_links: list[tuple[str, str]], call_links: list[tuple[int, str]], options: str = ""
) -> None:
    links = {
        "version": 1,
        "element_links": [
            {"source": "pkg/overview.puml", "alias": alias, "target": target} for alias, target in element_links
        ],
        "call_links": [
            {"source": "pkg/overview.puml", "line": line, "method": method, "targets": ["pkg/detail.puml"]}
            for line, method in call_links
        ],
    }
    _write(
        root,
        {
            "conf.py": "",
            "index.rst": "Index\n=====\n\n.. toctree::\n\n   pkg/overview\n   pkg/detail\n",
            "pkg/overview.rst": "Overview\n========\n\n.. uml:: overview.puml\n   :caption: The overview\n"
            "   :align: center\n   :name: fig-overview\n" + options + "\nSee :numref:`fig-overview`.\n",
            "pkg/detail.rst": "Detail\n======\n\n.. uml:: detail.puml\n",
            "pkg/overview.puml": _PUML,
            "pkg/overview.puml.score.svg": _SVG,
            "pkg/detail.puml": _DETAIL,
            "pkg/detail.puml.score.svg": _SVG,
            "diagram_links.json": json.dumps(links),
        },
    )


def _embedded_svg(root: Path, page: str) -> str:
    (url,) = re.findall(r'<object data="\.\./(_images/score-\w+\.svg)"', (root / "out" / page).read_text())
    return (root / "out" / url).read_text()


def test_links_and_embeds_the_drawn_svg_without_plantuml(tmp_path: Path) -> None:
    _project(tmp_path, [("Proxy", "pkg/detail.puml")], [(4, "Get")])

    warnings = _build(tmp_path, parallel=4)

    assert warnings == ""
    page = (tmp_path / "out" / "pkg" / "overview.html").read_text()
    assert 'style="width:10px;height:20px;"' in page
    assert 'id="fig-overview"' in page
    assert "align-center" in page
    assert "The overview" in page
    overview = _embedded_svg(tmp_path, "pkg/overview.html")
    assert overview.count(' href="../pkg/detail.html#detail"') == 2
    assert 'href="../pkg/overview.html#card"' in overview
    assert 'href="../pkg/detail.html#card"' in _embedded_svg(tmp_path, "pkg/detail.html")


def test_finds_the_svg_of_a_diagram_staged_as_symlink(tmp_path: Path) -> None:
    root = tmp_path / "docs"
    _project(root, [], [])
    # The diagram has its origin elsewhere, without an SVG beside it.
    _stage(root, tmp_path / "origin")
    (tmp_path / "origin" / "overview.puml.score.svg").rename(tmp_path / "drawn.svg")
    (root / "pkg" / "overview.puml.score.svg").unlink()
    (root / "pkg" / "overview.puml.score.svg").symlink_to(tmp_path / "drawn.svg")

    warnings = _build(root)

    assert warnings == ""
    assert "card" in _embedded_svg(root, "pkg/overview.html")


def test_warns_about_each_link_without_a_place(tmp_path: Path) -> None:
    _project(tmp_path, [("Ghost", "pkg/detail.puml")], [(3, "Get")])

    warnings = _build(tmp_path)

    assert "clickable_plantuml: pkg/overview.puml: no link for element Ghost" in warnings
    assert "clickable_plantuml: pkg/overview.puml: no link for call Get on line 3" in warnings
    assert len(warnings.strip().splitlines()) == 2


def test_a_changed_svg_makes_its_page_outdated(tmp_path: Path) -> None:
    _project(tmp_path, [], [])
    _build(tmp_path)
    _write(tmp_path, {"pkg/detail.puml.score.svg": _SVG.replace("20px", "30px")})

    _build(tmp_path)

    assert "30px" in (tmp_path / "out" / "pkg" / "detail.html").read_text()


def test_draws_itself_with_a_replaced_command(tmp_path: Path) -> None:
    _project(tmp_path, [], [])

    warnings = _build(tmp_path, command="false --theme")

    assert "error while running plantuml" in warnings
    assert not list((tmp_path / "out" / "_images").glob("score-*"))


def test_the_html_format_of_a_diagram_sets_the_base_of_its_links(tmp_path: Path) -> None:
    _project(tmp_path, [("Proxy", "pkg/detail.puml")], [], options="   :html_format: svg_obj\n")

    # The detail page has no option: Sphinx draws it with the failing command.
    _build(tmp_path, output_format="png")

    assert ' href="../pkg/detail.html#detail"' in _embedded_svg(tmp_path, "pkg/overview.html")


def test_the_svg_suffix_is_the_one_of_the_bazel_rules() -> None:
    bzl = Path(os.environ["DIAGRAM_SVGS_BZL"]).read_text(encoding="utf-8")

    assert f'SCORE_SVG_SUFFIX = "{clickable_plantuml._SVG_SUFFIX}"' in bzl
