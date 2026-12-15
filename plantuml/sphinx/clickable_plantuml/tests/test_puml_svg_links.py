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
"""Unit tests for puml_svg_links, on the parts of PlantUML's output it relies on."""

from __future__ import annotations

import xml.etree.ElementTree as ET

import pytest
from puml_source import start_line
from puml_svg_links import link_call, link_element, link_page_anchors, link_refs, link_svg

_SVG = "{http://www.w3.org/2000/svg}"
_XLINK = "{http://www.w3.org/1999/xlink}"


def _svg(body: str) -> bytes:
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><g>{body}</g></svg>'
    ).encode()


def _root(body: str) -> ET.Element:
    return ET.fromstring(_svg(body))


def _group(kind: str, name: str, content: str = "<rect/>") -> str:
    return f'<g class="{kind}" data-qualified-name="{name}">{content}</g>'


def _message(line: int, *texts: str) -> str:
    labels = "".join(f"<text>{text}</text>" for text in texts)
    return f'<g class="message" data-source-line="{line}"><polygon/><line/>{labels}</g>'


def _links(root: ET.Element) -> list[tuple[str, list[str]]]:
    """Each link with what it wraps: the texts, or else the tags."""
    return [
        (a.get("href"), [e.text for e in a.iter(f"{_SVG}text")] or [e.tag.removeprefix(_SVG) for e in a])
        for a in root.iter(f"{_SVG}a")
    ]


def _linked_names(root: ET.Element) -> list[str]:
    return [g.get("data-qualified-name") for g in root.iter(f"{_SVG}g") if g.find(f"{_SVG}a") is not None]


@pytest.mark.parametrize(
    ("alias", "name"),
    [("comp", "sl.comp"), ("sl.comp", "sl.comp"), ("lib.so", "pkg.lib.so"), ("a::B", "a..B"), ("a.B", "ns.a..B")],
)
def test_link_element_finds_its_alias(alias: str, name: str) -> None:
    root = _root(_group("entity", name, "<rect/><text>Label</text>") + _group("entity", "other"))

    assert link_element(root, alias, "u.html")
    assert _linked_names(root) == [name]
    (anchor,) = root.iter(f"{_SVG}a")
    assert [child.tag.removeprefix(_SVG) for child in anchor] == ["rect", "text"]
    assert {anchor.get(key) for key in ("href", "title", f"{_XLINK}href", f"{_XLINK}title")} == {"u.html"}
    assert anchor.get("target") == "_top"


def test_link_element_prefers_the_full_name() -> None:
    root = _root(_group("entity", "comp") + _group("entity", "sl.comp"))

    assert link_element(root, "comp", "u.html")
    assert _linked_names(root) == ["comp"]


@pytest.mark.parametrize(
    "body",
    [
        _group("entity", "a.Foo") + _group("entity", "b.Foo"),
        _group("entity", "a.Foo") + _group("entity", "a..Foo"),
        _group("entity", "Fool"),
        _group("participant-lifeline", "Foo"),
        _group("link", "Foo"),
    ],
)
def test_link_element_needs_exactly_one_element(body: str) -> None:
    root = _root(body)

    assert not link_element(root, "Foo", "u.html")
    assert not _links(root)


def test_link_element_links_head_and_tail_of_a_participant() -> None:
    root = _root(
        _group("participant-lifeline", "App")
        + _group("participant participant-head", "App")
        + _group("participant participant-tail", "App")
    )

    assert link_element(root, "App", "u.html")
    assert _links(root) == [("u.html", ["rect"]), ("u.html", ["rect"])]


def test_link_element_replaces_a_link_the_diagram_gives_the_element() -> None:
    root = _root(_group("entity", "P", '<a href="page.html#x"><rect/><text>P</text></a>'))

    assert link_element(root, "P", "u.html")
    assert _links(root) == [("u.html", ["P"])]


def test_link_call_wraps_the_label_after_the_autonumber() -> None:
    root = _root(_message(6, "1", "Get(key,", "other)"))

    assert link_call(root, 7, "Get", "u.html", "Refined by: a, b")
    assert _links(root) == [("u.html", ["Get(key,", "other)"])]
    (anchor,) = root.iter(f"{_SVG}a")
    assert anchor.get("title") == "Refined by: a, b"
    assert [(t.get("fill"), t.get("text-decoration")) for t in anchor] == [("#00F", "underline")] * 2


@pytest.mark.parametrize(
    ("uml", "line", "drawn"),
    [
        ("@startuml\nA -> B : Get()\n@enduml\n", 2, 1),
        ("' h\n' h\n@startuml\nA -> B : Get()\n@enduml\n", 4, 1),
        ("﻿@startuml\nA -> B : Get()\n@enduml\n", 2, 1),
        ("\ufeff' h\n@startuml\nA -> B : Get()\n@enduml\n", 3, 1),
        ("' h\nA -> B : Get()\n", 2, 2),
        ("' h\n  @startuml\nA -> B : Get()\n  @enduml\n", 3, 3),
    ],
)
def test_link_call_counts_lines_as_plantuml_does(uml: str, line: int, drawn: int) -> None:
    root = _root(_message(drawn, "Get()"))

    assert link_call(root, line, "Get", "u.html", start_line=start_line(uml))


@pytest.mark.parametrize(
    "body",
    [_message(5, "Get()"), _message(6, "Getter()"), _message(6, "Get()") + _message(6, "Get(x)")],
)
def test_link_call_needs_exactly_one_message(body: str) -> None:
    root = _root(body)

    assert not link_call(root, 7, "Get", "u.html")
    assert not _links(root)


_REF = (
    '<text fill="#000">ref</text>'
    '<a href="#score-ref-9" title="#score-ref-9"><text fill="#00F" text-decoration="underline">arch-ref d</text></a>'
)


def test_link_refs_sets_the_url_of_the_marker() -> None:
    root = _root(_REF)

    assert link_refs(root, {9: "d.html", 4: "e.html"}) == [4]
    assert _links(root) == [("d.html", ["arch-ref d"])]
    (anchor,) = root.iter(f"{_SVG}a")
    assert anchor.get("title") == "d.html"


def test_link_refs_draws_a_marker_without_target_as_plain_text() -> None:
    root = _root(_REF)

    assert link_refs(root, {}) == []
    assert not _links(root)
    header, text = root.find(f"{_SVG}g")
    assert (header.text, text.text) == ("ref", "arch-ref d")
    assert text.get("fill") == "#000"
    assert text.get("text-decoration") is None


def test_link_page_anchors_points_them_at_the_page() -> None:
    root = _root(
        '<a href="#card" title="#card"><text>a</text></a>'
        '<a href="#other" title="tip"><text>b</text></a>'
        '<a href="x.html#card" title="x.html#card"><text>c</text></a>' + _REF
    )

    link_page_anchors(root, "../page.html")

    assert [(a.get("href"), a.get("title")) for a in root.iter(f"{_SVG}a")] == [
        ("../page.html#card", "../page.html#card"),
        ("../page.html#other", "tip"),
        ("x.html#card", "x.html#card"),
        ("#score-ref-9", "#score-ref-9"),
    ]


def test_link_svg_names_what_it_could_not_link() -> None:
    body = _group("entity", "A") + _message(1, "Get()")

    svg, _, unmatched = link_svg(
        _svg(body),
        {"A": "a.html", "B": "b.html"},
        [(2, "Get", "c.html", None), (3, "Put", "d.html", None)],
        {7: "e.html"},
        "page.html",
    )

    assert unmatched == ["element B", "call Put on line 3", "arch-ref on line 7"]
    assert [href for href, _ in _links(ET.fromstring(svg))] == ["a.html", "c.html"]
    assert svg.startswith(b'<svg xmlns="http://www.w3.org/2000/svg"')


def test_link_svg_keeps_the_prefixes_and_returns_the_style() -> None:
    drawn = _svg(_group("entity", "A")).replace(b"<svg ", b'<svg style="width:1px;" ', 1)

    linked = link_svg(drawn, {"A": "a.html"}, [], {}, "")

    assert linked.style == "width:1px;"
    assert b'xmlns:xlink="http://www.w3.org/1999/xlink"' in linked.data
    assert b'xlink:href="a.html"' in linked.data
    assert b"ns0" not in linked.data
    ET.fromstring(linked.data)
