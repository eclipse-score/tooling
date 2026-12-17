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
"""Assemble a failure-mode-centric ``safety_analysis.rst`` page.

The page is pivoted around the safety chain: an overview summary table followed
by one section per failure mode, each containing the failure-mode detail and one
card per root cause (``RootCause``) of that failure mode, holding the rationale
and the measures (``AoU``, ``CompReq``, ``AssumedSystemReq``) of its
``RootCauseAssessment``.  A failure mode links to the fault-tree diagrams that cover
it; a "Fault Trees" section shows every diagram once, listing the failure modes it
covers.  In a diagram, each failure mode, root cause and transfer gate links to its
place on this page (``fault_trees.json`` tells which elements a diagram draws).
Failure modes without a root cause and measures no assessment lists still render,
so nothing is dropped.

Each root cause is listed by exactly one ``RootCauseAssessment`` (``root_causes``
field), which names the measures addressing it (``measures`` field: an ``AoU``,
a ``CompReq`` or an ``AssumedSystemReq`` and its version).  A root cause without
an assessment renders as "Not assessed"; an assessment without measures as "Not applicable".

All links (``RootCause`` -> ``FailureMode``, assessment -> ``RootCause`` /
measure) are regular, strongly-typed TRLC references (see
``puml_fta::render_trlc_stub``), so a single in-process TRLC parse (via the
extended ``TRLCRST`` library) backs the whole page.  Coverage of the links is
checked by lobster and the ``safety_analysis_check`` TRLC plugin; this tool only
renders and tolerates inconsistent inputs.
"""

from __future__ import annotations

import argparse
import dataclasses
import json
import logging
import re
import sys
from pathlib import Path
from typing import TYPE_CHECKING

from tool_logging import add_log_level_argument, configure_logging
from trlc_rst import TRLCRST, TRLCParseError

if TYPE_CHECKING:
    from trlc.ast import Record_Object

logger = logging.getLogger(__name__)

# Overview summary table (one row per failure mode): header and field of each
# column after the failure-mode name.
_OVERVIEW_COLUMNS = (
    ("Guidewords", "guidewords"),
    ("ASIL", "safety"),
    ("Interface", "interface"),
)

_OVERVIEW_TITLE = "Overview"
_FAILURE_MODES_TITLE = "Failure Modes"
_FAULT_TREES_TITLE = "Fault Trees"
_SAFETY_MEASURES_TITLE = "Safety Measures"
_ROOT_CAUSES_TITLE = "Root Causes"

# Measure kind -> sphinx-design badge role and human-readable label.
_MEASURE_KIND_BADGE = {
    "AoU": "bdg-info",
    "CompReq": "bdg-success",
    "AssumedSystemReq": "bdg-primary",
}
_MEASURE_KIND_LABEL = {
    "AoU": "Assumption of Use",
    "CompReq": "Control Measure",
    "AssumedSystemReq": "Assumed System Requirement",
}

# ASIL value -> sphinx-design badge role (severity-coloured).
_ASIL_BADGE = {
    "QM": "bdg-secondary",
    "B": "bdg-warning",
    "D": "bdg-danger",
}
_DEFAULT_BADGE = "bdg-secondary"
_VERSION_BADGE = "bdg-light"
_GUIDEWORD_BADGE = "bdg-info"

_FAULT_TREES_VERSION = 1


def _heading(text: str, char: str) -> str:
    return f"{text}\n{char * len(text)}\n"


def _indent(text: str, n: int = 3) -> str:
    """Indent every non-empty line of *text* by *n* spaces (for nesting under a
    directive); blank lines are kept empty."""
    pad = " " * n
    return "\n".join(pad + line if line.strip() else "" for line in text.splitlines())


def _anchor(fqn: str) -> str:
    """Sphinx cross-reference label derived from a fully-qualified name."""
    return "safety-analysis-" + re.sub(r"[^0-9a-zA-Z]+", "-", fqn).strip("-").lower()


def _ref(fqn: str, name: str) -> str:
    return _ref_text(_anchor(fqn), name)


def _ref_text(anchor: str, name: str) -> str:
    return f":ref:`{name} <{anchor}>`"


def _diagram_anchor(fta_package: str, diagram: str) -> str:
    """Label for a fault-tree diagram; scoped by package so equal basenames never clash."""
    return _anchor(f"{fta_package} diagram {diagram}")


def _root_cause_anchor(fm_fqn: str, rc_fqn: str) -> str:
    """Label of a root-cause card; one per failure mode the root cause is listed under."""
    return _anchor(f"{fm_fqn} root cause {rc_fqn}")


@dataclasses.dataclass(frozen=True)
class _FaultTree:
    """What one fault tree of a diagram draws (an entry of ``fault_trees.json``)."""

    diagram: str
    failure_modes: tuple[str, ...]
    root_causes: tuple[str, ...]
    transfers: tuple[str, ...]


@dataclasses.dataclass(frozen=True)
class _Gate:
    diagram: str
    line: int
    alias: str


@dataclasses.dataclass(frozen=True)
class _TransferLink:
    gate: _Gate
    target: str
    destination_diagram: str
    destination_alias: str


@dataclasses.dataclass(frozen=True)
class _TransferEvidence:
    """What ``fault_trees.json`` says about transfer gates: where each leads, and which causes arrive through which."""

    links: tuple[_TransferLink, ...] = ()
    via: dict[str, dict[str, tuple[_Gate, ...]]] = dataclasses.field(default_factory=dict)


def _load_fault_trees(path: str) -> tuple[list[_FaultTree], _TransferEvidence]:
    """Read ``fault_trees.json`` written by ``puml_cli`` (FTA mode)."""
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    if data.get("version") != _FAULT_TREES_VERSION:
        raise ValueError(f"{path}: version {data.get('version')!r}, expected {_FAULT_TREES_VERSION}")
    trees = [
        _FaultTree(
            diagram=tree["diagram"],
            failure_modes=tuple(tree["failure_modes"]),
            root_causes=tuple(tree["root_causes"]),
            transfers=tuple(tree["transfers"]),
        )
        for tree in data["trees"]
    ]
    links = tuple(
        _TransferLink(
            _Gate(**link["gate"]),
            link["target"],
            link["destination_diagram"],
            link["destination_alias"],
        )
        for link in data.get("transfer_links", [])
    )
    via = {
        cause: {fm: tuple(_Gate(**gate) for gate in gates) for fm, gates in by_mode.items()}
        for cause, by_mode in data.get("via", {}).items()
    }
    return trees, _TransferEvidence(links, via)


def _escape(text: str) -> str:
    """Escape RST inline-markup characters in free text (e.g. a root-cause title)."""
    return re.sub(r"([\\*`_|])", r"\\\1", text)


@dataclasses.dataclass
class _Directive:
    """A renderable RST / sphinx-design directive node.

    Indentation and blank-line separation are handled centrally in
    :meth:`render`, so element builders stay declarative trees instead of
    hand-concatenated strings.  ``body`` items may be nested ``_Directive``\\ s
    or raw RST string blocks (e.g. a trlc_rst-rendered table or description).
    """

    name: str
    arg: str = ""
    options: dict = dataclasses.field(default_factory=dict)
    body: list = dataclasses.field(default_factory=list)

    def render(self) -> str:
        lines = [f".. {self.name}::" + (f" {self.arg}" if self.arg else "")]
        for key, value in self.options.items():
            lines.append(f"   :{key}: {value}")
        blocks = [b for b in (_render_block(x) for x in self.body if x) if b]
        if blocks:
            lines.append("")
            lines.append(_indent("\n\n".join(blocks)))
        return "\n".join(lines)


def _render_block(block) -> str:
    """Render a nested directive node or a raw RST string block."""
    if isinstance(block, _Directive):
        return block.render()
    return str(block).rstrip("\n")


# --- sphinx-design element builders (declarative; no manual indentation) ----


def _grid(items: list, columns: int = 2, gutter: int | None = None) -> _Directive:
    options = {} if gutter is None else {"gutter": gutter}
    return _Directive("grid", str(columns), options, list(items))


def _grid_item(body, options: dict | None = None) -> _Directive:
    """A bare grid cell (no card chrome)."""
    return _Directive("grid-item", options=options or {}, body=[body])


def _card(title: str, body) -> _Directive:
    """A ``grid-item-card``; *title* may be empty for a header-less card."""
    return _Directive("grid-item-card", title, body=body if isinstance(body, list) else [body])


def _badge(role: str, text: str) -> str:
    return f":{role}:`{text}`"


def _asil_badge(safety: str) -> str:
    return _badge(_ASIL_BADGE.get(safety, _DEFAULT_BADGE), f"ASIL {safety}")


# ---------------------------------------------------------------------------
# Record queries
# ---------------------------------------------------------------------------


def _measures_of_assessment(assessment: Record_Object) -> list[str]:
    """Fqns of the measures an assessment lists (``MeasureId.item``)."""
    return [m.get("item") for m in assessment.to_python_dict().get("measures") or []]


def _pinned_versions(assessment: Record_Object) -> dict[str, int]:
    """``{measure fqn: version}`` an assessment pins (``MeasureId.version``)."""
    return {m.get("item"): m.get("version") for m in assessment.to_python_dict().get("measures") or []}


def _assessments_by_root_cause(obj_map: dict) -> dict[str, list[str]]:
    """``{root cause fqn: [assessment fqn, ...]}`` over all ``RootCauseAssessment`` records."""
    result: dict[str, list[str]] = {}
    for fqn, obj in obj_map.items():
        if obj.n_typ.name != "RootCauseAssessment":
            continue
        for rc_fqn in dict.fromkeys(obj.to_python_dict().get("root_causes") or []):
            result.setdefault(rc_fqn, []).append(fqn)
    return result


# ---------------------------------------------------------------------------
# Element renderers — each returns a directive node (or None)
# ---------------------------------------------------------------------------


def _code_list(values: list[str]) -> str:
    """*values* (record names, enum literals) as comma-separated literals."""
    return ", ".join(f"``{value}``" for value in values)


def _diagram_link(diagrams: dict[str, str], diagram: str) -> str:
    """Reference to the staged *diagram*, or its escaped name when it is not staged."""
    return _ref_text(diagrams[diagram], diagram) if diagram in diagrams else _escape(diagram)


def _attr_grid(obj: Record_Object, fault_trees: list[str] | None = None) -> _Directive | None:
    """FM attributes: guidewords/ASIL as centred chips (no card chrome),
    interface/failure-effect/fault-tree links as titled cards; a gutter separates the rows.
    """
    fields = obj.to_python_dict()
    items = []
    guidewords = fields.get("guidewords")
    if guidewords:
        chips = " ".join(_badge(_GUIDEWORD_BADGE, guideword) for guideword in guidewords)
        items.append(_grid_item(chips, {"class": "sd-text-center"}))
    safety = fields.get("safety")
    if safety:
        items.append(_grid_item(_asil_badge(safety), {"class": "sd-text-center"}))
    interface = fields.get("interface")
    if interface:
        items.append(_card("Interface", _code_list(interface)))
    failure_effect = fields.get("failureeffect")
    if failure_effect:
        items.append(_card("Failure Effect", failure_effect))
    if fault_trees:
        title = "Fault Trees" if len(fault_trees) > 1 else "Fault Tree"
        items.append(_card(title, ", ".join(fault_trees)))
    return _grid(items, columns=2, gutter=3) if items else None


def _description_card(renderer: TRLCRST, fqn: str) -> _Directive | None:
    """Description as a prominent card in a ``grid:: 1`` so its borders align
    with the attribute grid above."""
    description = renderer.field_value_for(fqn, "description")
    if not description:
        return None
    return _grid([_card("Description", description)], columns=1)


def _measure_card(
    renderer: TRLCRST, fqn: str, obj: Record_Object, unused: bool = False, version: int | None = None
) -> _Directive:
    """One measure card: bold ID with an inline kind badge, an ASIL badge and a
    version badge (if present), then description.

    Both the ID line and the description are direct text content of the card
    (not nested grids), so they align at the same indentation as the Description
    card body above.  An *unused* measure, which no assessment lists, is flagged.
    *version* is the version an assessment pins; it defaults to the record's own.
    """
    kind = obj.n_typ.name
    fields = obj.to_python_dict()
    kind_badge = _badge(_MEASURE_KIND_BADGE.get(kind, _DEFAULT_BADGE), _MEASURE_KIND_LABEL.get(kind, kind))
    safety = fields.get("safety", "")
    safety_badge = " " + _asil_badge(safety) if safety else ""
    shown_version = version if version is not None else fields.get("version")
    version_badge = " " + _badge(_VERSION_BADGE, f"v{shown_version}") if shown_version is not None else ""
    unused_badge = " " + _badge("bdg-warning", "Not in an assessment") if unused else ""
    header_text = f"**{obj.name}** {kind_badge}{safety_badge}{version_badge}{unused_badge}"
    description = renderer.field_value_for(fqn, "description")
    body: list = [header_text]
    if description:
        body.append(description)
    return _card("", body)


def _measures_grid(
    renderer: TRLCRST,
    obj_map: dict,
    measures: list[str],
    unused: set[str] | None = None,
    versions: dict[str, int] | None = None,
) -> _Directive | None:
    cards = [
        _measure_card(renderer, fqn, obj_map[fqn], fqn in (unused or ()), (versions or {}).get(fqn))
        for fqn in measures
        if fqn in obj_map
    ]
    return _grid(cards, columns=1) if cards else None


def _assessment_blocks(renderer: TRLCRST, obj_map: dict, assessment_fqn: str | None) -> list:
    """Card body for the assessment of a root cause: name, rationale and measures."""
    if assessment_fqn is None:
        return [_badge("bdg-danger", "Not assessed")]
    assessment = obj_map[assessment_fqn]
    measures = _measures_of_assessment(assessment)
    header = f"**{assessment.name}** {_asil_badge(assessment.to_python_dict()['safety'])}"
    if not measures:
        header += " " + _badge("bdg-secondary", "Not applicable")
    return [
        header,
        renderer.field_value_for(assessment_fqn, "rationale"),
        _measures_grid(renderer, obj_map, measures, versions=_pinned_versions(assessment)),
    ]


def _root_cause_card(
    renderer: TRLCRST,
    obj_map: dict,
    rc_fqn: str,
    diagrams: dict[str, str],
    assessments: dict[str, str],
    anchor: str,
    gates: tuple[_Gate, ...] = (),
) -> _Directive:
    """One root-cause card: title, source diagram/line, and its assessment.

    *anchor* labels the card, so a diagram can link to it.
    """
    fields = obj_map[rc_fqn].to_python_dict()
    diagram = fields.get("diagram", "")
    body: list = [f".. _{anchor}:", f"Source: {_diagram_link(diagrams, diagram)}, line {fields.get('line')}"]
    if gates:
        body.append(
            "Via transfer gates: "
            + ", ".join(
                f"``{gate.alias}`` ({_diagram_link(diagrams, gate.diagram)}, line {gate.line})" for gate in gates
            )
        )
    body.extend(_assessment_blocks(renderer, obj_map, assessments.get(rc_fqn)))
    return _card(_escape(fields.get("title", "")), body)


def _root_causes_for_failure_mode(obj_map: dict, fm_fqn: str) -> list[str]:
    """``RootCause`` fqns whose ``failure_modes`` contain *fm_fqn*."""
    return [
        fqn
        for fqn, obj in obj_map.items()
        if obj.n_typ.name == "RootCause" and fm_fqn in (obj.to_python_dict().get("failure_modes") or [])
    ]


def _fault_trees_for_failure_mode(fm_fqn: str, trees: list[_FaultTree], diagrams: dict[str, str]) -> list[str]:
    """Links to the diagrams with a fault tree of *fm_fqn*, sorted by name."""
    names = {tree.diagram for tree in trees if fm_fqn in tree.failure_modes}
    return [_diagram_link(diagrams, name) for name in sorted(names)]


def _fm_dropdown(
    renderer: TRLCRST,
    obj_map: dict,
    fqn: str,
    diagrams: dict[str, str],
    assessments: dict[str, str],
    trees: list[_FaultTree],
    evidence: _TransferEvidence,
) -> _Directive:
    """One collapsible failure-mode dropdown.

    The Root Causes part is omitted for a failure mode no fault tree covers.
    """
    root_causes = _root_causes_for_failure_mode(obj_map, fqn)
    fault_trees = _fault_trees_for_failure_mode(fqn, trees, diagrams)
    body = [_attr_grid(obj_map[fqn], fault_trees), _description_card(renderer, fqn)]
    cards = [
        _root_cause_card(
            renderer,
            obj_map,
            rc,
            diagrams,
            assessments,
            _root_cause_anchor(fqn, rc),
            evidence.via.get(obj_map[rc].name, {}).get(fqn, ()),
        )
        for rc in root_causes
    ]
    if cards:
        body.append(_Directive("rubric", _ROOT_CAUSES_TITLE))
        body.append(_grid(cards, columns=1))
    return _Directive("dropdown", fqn, {"name": _anchor(fqn)}, body)


# ---------------------------------------------------------------------------
# Section renderers — top-level page sections (return RST strings)
# ---------------------------------------------------------------------------


def _render_overview(obj_map: dict, fm_fqns: list[str]) -> str:
    if not fm_fqns:
        return ""
    lines = [".. list-table::", "   :header-rows: 1", "", "   * - Failure Mode"]
    lines.extend(f"     - {header}" for header, _ in _OVERVIEW_COLUMNS)
    for fqn in fm_fqns:
        obj = obj_map[fqn]
        fields = obj.to_python_dict()
        lines.append(f"   * - {_ref(fqn, obj.name)}")
        for _, field_name in _OVERVIEW_COLUMNS:
            value = fields.get(field_name) or ""
            lines.append(f"     - {_code_list(value) if isinstance(value, list) else value}")
    lines.append("")
    return _heading(_OVERVIEW_TITLE, "-") + "\n" + "\n".join(lines) + "\n"


def _render_failure_modes(
    renderer: TRLCRST,
    obj_map: dict,
    fm_fqns: list[str],
    diagrams: dict[str, str],
    assessments: dict[str, str],
    trees: list[_FaultTree],
    evidence: _TransferEvidence,
) -> str:
    dropdowns = [_fm_dropdown(renderer, obj_map, fqn, diagrams, assessments, trees, evidence) for fqn in fm_fqns]
    body = "\n\n".join(d.render() for d in dropdowns)
    return _heading(_FAILURE_MODES_TITLE, "-") + "\n" + body + "\n"


def _fm_ref(obj_map: dict, fqn: str) -> str:
    """Reference to the dropdown of failure mode *fqn*, or its name when it has none."""
    return _ref(fqn, obj_map[fqn].name) if fqn in obj_map else f"``{fqn}``"


def _tooltip(text: str) -> str:
    """*text* as a PlantUML link tooltip, which ends at the first closing brace."""
    return re.sub(r"[\[\]{}\s]+", " ", text).strip()


def _transfer_diagram_links(
    obj_map: dict, fta_package: str, diagram: str, trees: list[_FaultTree], evidence: _TransferEvidence
) -> dict[str, tuple[str, str]]:
    """Links of the transfer gates of *diagram*: a failure mode to its dropdown, any other destination to its diagram."""
    if not evidence.links:
        return {
            target: (_anchor(target), f"Transfer into {target}")
            for tree in trees
            if tree.diagram == diagram
            for target in tree.transfers
            if target in obj_map
        }
    return {
        link.gate.alias: (
            _anchor(link.target) if link.target in obj_map else _diagram_anchor(fta_package, link.destination_diagram),
            f"Transfer into {link.target}",
        )
        for link in evidence.links
        if link.gate.diagram == diagram
    }


def _diagram_links(
    obj_map: dict, fta_package: str, diagram: str, trees: list[_FaultTree], evidence: _TransferEvidence
) -> list[str]:
    """``url of`` lines linking what *diagram* draws to its place on the page.

    Only drawn elements get a line, as PlantUML rejects a link on an unknown alias.
    A node covering several failure modes shows each as a note aliased ``fm.<fqn>``
    (see ``fta_metamodel.puml``); a node covering one is linked itself. A root cause
    links to its card under the first failure mode of its tree.
    """
    links: dict[str, tuple[str, str]] = {}
    for tree in (t for t in trees if t.diagram == diagram):
        for fm in (fm for fm in tree.failure_modes if fm in obj_map):
            links.setdefault(fm if len(tree.failure_modes) == 1 else f"fm.{fm}", (_anchor(fm), fm))
        for name in tree.root_causes:
            rc_fqn = f"{fta_package}.{name}"
            if rc_fqn not in obj_map:
                continue
            fields = obj_map[rc_fqn].to_python_dict()
            listed_under = fields.get("failure_modes") or []
            first = next(
                (fm for fm in (tree.failure_modes or listed_under) if fm in obj_map and fm in listed_under), None
            )
            if first is not None:
                links.setdefault(name, (_root_cause_anchor(first, rc_fqn), _tooltip(fields.get("title", ""))))
    links.update(_transfer_diagram_links(obj_map, fta_package, diagram, trees, evidence))
    return [f"url of {alias} is [[#{anchor}{{{tip}}}]]" for alias, (anchor, tip) in links.items()]


def _linked_source(source: str, links: list[str]) -> str:
    """*source* with *links* added before its closing ``@enduml``; unchanged without links or ``@enduml``."""
    end = source.rfind("@enduml")
    if end < 0 or not links:
        return source
    return source[:end] + "\n".join(links) + "\n" + source[end:]


def _render_diagram(obj_map: dict, diagram: str, trees: list[_FaultTree]) -> str:
    """Failure modes and transfers of *diagram* followed by the diagram itself."""
    own = [tree for tree in trees if tree.diagram == diagram]
    failure_modes = dict.fromkeys(fm for tree in own for fm in tree.failure_modes)
    transfers = dict.fromkeys(target for tree in own for target in tree.transfers)
    parts = []
    if failure_modes:
        parts.append("Failure modes: " + ", ".join(_fm_ref(obj_map, fm) for fm in failure_modes))
    if transfers:
        parts.append("Transfers into: " + ", ".join(_fm_ref(obj_map, target) for target in transfers))
    parts.append(_Directive("uml", diagram).render())
    return "\n\n".join(parts)


def _render_fault_trees(obj_map: dict, diagrams: dict[str, str], trees: list[_FaultTree]) -> str:
    if not diagrams:
        return ""
    parts = [_heading(_FAULT_TREES_TITLE, "-")]
    for diagram, anchor in diagrams.items():
        label = f".. _{anchor}:"
        body = _render_diagram(obj_map, diagram, trees)
        parts.append(f"{label}\n\n{_heading(diagram, '~')}\n{body}\n")
    return "\n".join(parts)


def _render_measures(renderer: TRLCRST, obj_map: dict, measure_fqns: list[str], unused: set[str]) -> str:
    if not measure_fqns:
        return ""
    grid = _measures_grid(renderer, obj_map, measure_fqns, unused)
    body = grid.render() if grid is not None else ""
    return _heading(_SAFETY_MEASURES_TITLE, "-") + "\n" + body + "\n"


def _build_body(
    renderer: TRLCRST,
    title: str,
    fta_package: str,
    diagram_names: list[str],
    metadata: str = "",
    trees: list[_FaultTree] | None = None,
    evidence: _TransferEvidence | None = None,
) -> str:
    trees = trees or []
    evidence = evidence or _TransferEvidence()
    obj_map = renderer.objects_by_fqn()
    fm_fqns = [fqn for fqn, obj in obj_map.items() if obj.n_typ.name == "FailureMode"]
    diagrams = {name: _diagram_anchor(fta_package, name) for name in sorted(set(diagram_names))}
    by_root_cause = _assessments_by_root_cause(obj_map)
    assessments = {rc_fqn: fqns[0] for rc_fqn, fqns in by_root_cause.items()}
    listed = {
        measure_fqn
        for fqn, obj in obj_map.items()
        if obj.n_typ.name == "RootCauseAssessment"
        for measure_fqn in _measures_of_assessment(obj)
    }
    # An assumed system requirement is shown only when an assessment lists it.
    measure_fqns = [
        fqn
        for fqn, obj in obj_map.items()
        if obj.n_typ.name in ("AoU", "CompReq") or (obj.n_typ.name == "AssumedSystemReq" and fqn in listed)
    ]

    sections = [
        f"{metadata}\n" if metadata else "",
        _heading(title, "="),
        _render_overview(obj_map, fm_fqns),
        _render_failure_modes(renderer, obj_map, fm_fqns, diagrams, assessments, trees, evidence),
        _render_fault_trees(obj_map, diagrams, trees),
        _render_measures(renderer, obj_map, measure_fqns, set(measure_fqns) - listed),
    ]
    return "\n".join(s for s in sections if s)


def _write_linked_diagrams(
    renderer: TRLCRST,
    fta_package: str,
    trees: list[_FaultTree],
    sources: dict[str, str],
    directory: str,
    evidence: _TransferEvidence | None = None,
) -> None:
    """Write each diagram of *sources* with its links to *directory*, under its basename; the page links them."""
    obj_map = renderer.objects_by_fqn()
    evidence = evidence or _TransferEvidence()
    for name, source in sources.items():
        linked = _linked_source(source, _diagram_links(obj_map, fta_package, name, trees, evidence))
        Path(directory, name).write_text(linked, encoding="utf-8")


def main() -> None:
    """Assemble the safety analysis page from the TRLC inputs on the command line."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, help="Output safety_analysis.rst path.")
    parser.add_argument("--template", required=True, help="RST template path (must contain a '{body}' placeholder).")
    parser.add_argument("--title", required=True, help="Page title.")
    parser.add_argument("--metadata", default="", help="RST file-wide metadata (field list) at the start of the page.")
    parser.add_argument(
        "--fta-package",
        required=True,
        dest="fta_package",
        help="TRLC package of the generated RootCause records; scopes the diagram labels.",
    )
    parser.add_argument(
        "--fta-events",
        required=True,
        dest="fta_events",
        help="fta_events.trlc produced by puml_cli FTA mode (the generated RootCause records).",
    )
    parser.add_argument(
        "--fault-trees",
        required=True,
        dest="fault_trees",
        help="fault_trees.json produced by puml_cli FTA mode (what each diagram draws).",
    )
    parser.add_argument(
        "--diagrams",
        nargs="*",
        default=[],
        help="The fault-tree .puml diagrams; each is shown once, under its basename.",
    )
    parser.add_argument(
        "--linked-diagrams-dir",
        dest="linked_diagrams_dir",
        help="Directory to write each diagram to, under its basename, with the links to this page it draws.",
    )
    parser.add_argument("--failuremodes", nargs="*", default=[], help="FailureMode .trlc files.")
    parser.add_argument(
        "--assessments",
        nargs="*",
        default=[],
        help="RootCauseAssessment .trlc files.",
    )
    parser.add_argument(
        "--safetymeasures",
        nargs="*",
        default=[],
        help="AoU/CompReq/AssumedSystemReq .trlc files of the measure targets scoped to this safety_analysis target.",
    )
    parser.add_argument(
        "--dep-files",
        nargs="*",
        default=[],
        dest="dep_files",
        help="TRLC .rsl/.trlc files parsed for import resolution only; their records are not rendered.",
    )
    add_log_level_argument(parser)
    args = parser.parse_args()

    configure_logging(args.log_level)

    source_files = list(args.failuremodes) + list(args.assessments) + list(args.safetymeasures) + [args.fta_events]
    renderer = TRLCRST(
        input_directory=None,
        source_files=source_files,
        dep_files=list(args.dep_files),
    )
    try:
        renderer.parse_trlc_files()
    except TRLCParseError as exc:
        logger.error("TRLC parse error: %s", exc)
        sys.exit(1)

    try:
        trees, evidence = _load_fault_trees(args.fault_trees)
        diagram_sources = {Path(p).name: Path(p).read_text(encoding="utf-8") for p in args.diagrams}
    except (OSError, ValueError, KeyError, TypeError) as exc:
        logger.error("Cannot read fault trees or diagrams: %s", exc)
        sys.exit(1)

    body = _build_body(renderer, args.title, args.fta_package, list(diagram_sources), args.metadata, trees, evidence)
    if args.linked_diagrams_dir:
        _write_linked_diagrams(renderer, args.fta_package, trees, diagram_sources, args.linked_diagrams_dir, evidence)

    with open(args.template, encoding="utf-8", newline="") as fh:
        template = fh.read()
    if "{body}" not in template:
        logger.error("Template %r does not contain a '{body}' placeholder", args.template)
        sys.exit(1)
    rendered = template.replace("{body}", body)

    with open(args.output, "w", newline="", encoding="utf-8") as fh:
        fh.write(rendered)


if __name__ == "__main__":
    main()
