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
"""Put links into an SVG PlantUML has drawn; no Sphinx.

Relies on PlantUML's ``data-*`` group attributes, see
``rules_score/src/tests/plantuml_svg_contract_test.py``.
"""

from __future__ import annotations

import re
import xml.etree.ElementTree as ET
from collections.abc import Mapping, Sequence
from typing import NamedTuple

from puml_source import names_method

_SVG = "http://www.w3.org/2000/svg"
_XLINK = "http://www.w3.org/1999/xlink"

_REF_MARKER_RE = re.compile(r"#score-ref-(\d+)$")
_ELEMENT_KINDS = ("entity", "cluster", "participant")

CallLink = tuple[int, str, str, str | None]
"""``(line, method, url, tooltip)``; the line is the 1-based line of the source file."""


class LinkedSvg(NamedTuple):
    data: bytes
    style: str
    """The ``style`` of the root, which sizes the element embedding the SVG."""
    unmatched: list[str]
    """What could not be linked."""


def _tag(name: str) -> str:
    return f"{{{_SVG}}}{name}"


def _set_url(anchor: ET.Element, url: str, title: str) -> None:
    anchor.set("href", url)
    anchor.set(f"{{{_XLINK}}}href", url)
    anchor.set("title", title)
    anchor.set(f"{{{_XLINK}}}title", title)
    anchor.set("target", "_top")


def _unwrap(parent: ET.Element, anchor: ET.Element) -> None:
    index = list(parent).index(anchor)
    parent.remove(anchor)
    for offset, child in enumerate(anchor):
        parent.insert(index + offset, child)


def _wrap(parent: ET.Element, children: Sequence[ET.Element], url: str, title: str) -> None:
    """Move *children* of *parent* into a link standing where the first of them stood."""
    if not children:
        return
    anchor = ET.Element(_tag("a"))
    _set_url(anchor, url, title)
    index = list(parent).index(children[0])
    for child in children:
        parent.remove(child)
        anchor.append(child)
    parent.insert(index, anchor)


def _normalise(name: str) -> str:
    return name.replace("::", ".").replace("..", ".")


def link_element(root: ET.Element, alias: str, url: str) -> bool:
    """Link the one element *alias* names; False if it names none or several."""
    groups: dict[str, list[ET.Element]] = {}
    for group in root.iter(_tag("g")):
        kind = group.get("class", "").split(" ")[0]  # not "participant-lifeline"
        name = group.get("data-qualified-name")
        if name and kind in _ELEMENT_KINDS:
            groups.setdefault(_normalise(name), []).append(group)
    wanted = _normalise(alias)
    names = [wanted] if wanted in groups else [name for name in groups if name.endswith("." + wanted)]
    # `a::b` and `a.b` are two elements of one normalised name.
    if len(names) != 1 or len({group.get("data-qualified-name") for group in groups[names[0]]}) != 1:
        return False
    for group in groups[names[0]]:  # a participant has a head and a tail
        # The link of the element replaces one the diagram gives it; links cannot nest.
        for anchor in group.findall(_tag("a")):
            _unwrap(group, anchor)
        _wrap(group, list(group), url, url)
    return True


def link_call(
    root: ET.Element,
    line: int,
    method: str,
    url: str,
    title: str | None = None,
    start_line: int = 1,
) -> bool:
    """Link the label of the call of *method* on *line*; False unless exactly one matches.

    Args:
        start_line: Line of the ``@startuml`` of the diagram, 0 without one:
            ``data-source-line`` counts from it.
    """
    hits = []
    for group in root.iter(_tag("g")):
        if group.get("class") != "message" or group.get("data-source-line") != str(line - start_line):
            continue
        texts = group.findall(_tag("text"))
        for index, text in enumerate(texts):  # skips the `autonumber` text
            if names_method((text.text or "").strip(), method):
                hits.append((group, texts[index:]))  # all lines of the label
                break
    if len(hits) != 1:
        return False
    group, label = hits[0]
    for text in label:
        text.set("fill", "#00F")
        text.set("text-decoration", "underline")
    _wrap(group, label, url, title or url)
    return True


def link_refs(root: ET.Element, urls: Mapping[int, str]) -> list[int]:
    """Point the ``arch-ref`` link drawn for each line at its URL and remove those without one.

    Returns:
        The lines of *urls* that have no ``arch-ref``.
    """
    found = set()
    for parent in list(root.iter()):
        for anchor in parent.findall(_tag("a")):
            marker = _REF_MARKER_RE.match(anchor.get("href", ""))
            if not marker:
                continue
            line = int(marker[1])
            if line in urls:
                found.add(line)
                _set_url(anchor, urls[line], urls[line])
                continue
            siblings = list(parent)
            headers = [text for text in siblings[: siblings.index(anchor)] if text.text == "ref"]
            fill = headers[-1].get("fill") if headers else None
            for text in anchor:
                text.attrib.pop("text-decoration", None)
                if fill:
                    text.set("fill", fill)
            _unwrap(parent, anchor)
    return sorted(set(urls) - found)


def link_page_anchors(root: ET.Element, page_url: str) -> None:
    """Point each ``#anchor`` link at the anchor on the page embedding the diagram."""
    if not page_url:
        return
    for anchor in root.iter(_tag("a")):
        url = anchor.get("href", "")
        if not url.startswith("#") or _REF_MARKER_RE.match(url):
            continue
        title = anchor.get("title", url)
        _set_url(anchor, page_url + url, page_url + url if title == url else title)


def _serialise(root: ET.Element) -> bytes:
    """Write *root* with the prefixes PlantUML writes; changes *root*.

    ``ET.register_namespace`` would set them for the whole process.
    """
    for element in root.iter():
        element.tag = element.tag.removeprefix(f"{{{_SVG}}}")
        for name in [name for name in element.attrib if name.startswith(f"{{{_XLINK}}}")]:
            element.set(f"xlink:{name.rpartition('}')[2]}", element.attrib.pop(name))
    root.set("xmlns", _SVG)
    root.set("xmlns:xlink", _XLINK)
    return ET.tostring(root, encoding="utf-8")


def link_svg(
    svg: bytes,
    element_links: Mapping[str, str],
    call_links: Sequence[CallLink],
    ref_links: Mapping[int, str],
    page_url: str,
    start_line: int = 1,
) -> LinkedSvg:
    """Return *svg* with its links.

    Args:
        element_links: URL per alias.
        call_links: See `CallLink`.
        ref_links: URL per line of an ``arch-ref`` fragment.
        page_url: URL of the page embedding the diagram, as the SVG resolves it.
        start_line: See `link_call`.
    """
    root = ET.fromstring(svg)
    # Before any other link is added.
    link_page_anchors(root, page_url)
    unmatched = [f"element {alias}" for alias, url in element_links.items() if not link_element(root, alias, url)]
    unmatched += [
        f"call {method} on line {line}"
        for line, method, url, title in call_links
        if not link_call(root, line, method, url, title, start_line)
    ]
    unmatched += [f"arch-ref on line {line}" for line in link_refs(root, ref_links)]
    return LinkedSvg(_serialise(root), root.get("style", ""), unmatched)
