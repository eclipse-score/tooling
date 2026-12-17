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
"""Sphinx extension to make PlantUML diagrams clickable.

The links come from ``diagram_links.json`` files that ``rules_score`` stages
into the Sphinx source tree (``validation_cli --links-output``). The link rules
live in the validation tool (see ``validation/core/README.md``); this extension
only maps diagrams to documents and writes the links:

* an **element link** ``(source, alias, target)`` becomes
  ``url of <alias> is [[url]]`` in the diagram ``source``;
* a **call link** ``(source, line, method, targets)`` wraps the label of the
  message on ``line`` in ``[[url label]]``. The first target that is part of a
  document gets the link; with more than one, a tooltip names all of them.

A link whose target diagram is not part of any document is skipped.

Independent of ``diagram_links.json``, a ``[[#anchor]]`` link written in a diagram
points at that anchor on the page that embeds the diagram.

Where ``x.puml.score.svg`` stands beside ``x.puml``, the links go into that SVG (see
``puml_svg_links``) and it is embedded as is. Elsewhere they go into the PlantUML
source, which ``sphinxcontrib-plantuml`` draws.
"""

from __future__ import annotations

import functools
import hashlib
import json
import os
import posixpath
import re
import urllib.parse
from collections.abc import Callable, Collection
from pathlib import Path, PurePosixPath
from typing import Any

from docutils import nodes
from puml_source import link_ref_text, linked_label, names_method, split_message_label, start_line
from puml_svg_links import CallLink, link_svg
from sphinx.application import Sphinx
from sphinx.util import logging

logger = logging.getLogger(__name__)

_LINKS_FILE = "diagram_links.json"
_LINKS_VERSION = 1
# The SVG `DiagramRender` draws of `x.puml` (private/diagram_svgs.bzl).
_SVG_SUFFIX = ".score.svg"

# ---------------------------------------------------------------------------
# Environment attribute names
# ---------------------------------------------------------------------------

# {source_key: {alias: target_key}} — loaded once in builder-inited.
_ENV_ELEMENT_LINKS = "clickable_plantuml_element_links"
# {source_key: [(line, method, [target_key, ...])]} — loaded once in builder-inited.
_ENV_CALL_LINKS = "clickable_plantuml_call_links"
# {source_key: [(line, target_key)]} — loaded once in builder-inited.
_ENV_REF_LINKS = "clickable_plantuml_ref_links"
# {normalized_source_path: (docname, anchor_or_None)} — populated in doctree-read.
_ENV_PUML_DOCNAMES = "clickable_plantuml_puml_docnames"
# Absolute prefix to strip from PlantUML node paths to obtain canonical source keys.
_ENV_WORKSPACE_OFFSET = "clickable_plantuml_workspace_offset"
# Frozen set of known canonical source keys for fast membership checks.
_ENV_SOURCE_KEYS = "clickable_plantuml_source_keys"
# {real path of a diagram: its drawn SVG, relative to the source root}
_ENV_DRAWN_SVGS = "clickable_plantuml_drawn_svgs"
# {docname: count} of plantuml nodes that are in no link, per document.
_ENV_UNLINKED_NODE_COUNTS_BY_DOC = "clickable_plantuml_unlinked_node_counts_by_doc"

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------


def _find_parent_section_id(node: nodes.Node) -> str | None:
    """Return the HTML anchor of the closest ancestor section node, if any."""
    parent = node.parent
    while parent is not None:
        if isinstance(parent, nodes.section):
            ids: list[str] = parent.get("ids", [])
            if ids:
                return ids[0]
        parent = getattr(parent, "parent", None)
    return None


def _normalize_source_path(raw: str) -> str:
    """Normalise a source path to a forward-slash relative string."""
    return str(PurePosixPath(raw)).lstrip("/")


def _staged_path(source_key: str) -> str:
    """Return the path below a view directory at which the file of *source_key* is staged.

    A file of another repository has the key ``../<repo>/<path>`` and is staged
    at ``_repos/<module>/<path>`` (``rules_score``'s ``relative_source_path``),
    where ``<module>`` is the repository name without its version suffix:
    ``mod+``, ``mod+1.0`` and ``mod~1.0`` give ``mod``, while a repository of a
    module extension (``mod++ext+repo``) keeps its full name. Any other key is
    returned unchanged.

    Mirrors ``repo_segment`` in ``rules_score``'s ``label_path.bzl``; keep both
    in step (their tests share the example repository names).
    """
    if not source_key.startswith("../"):
        return source_key
    repo, _, path = source_key[len("../") :].partition("/")
    module = repo
    for separator in ("+", "~"):
        head, found, rest = repo.partition(separator)
        if found and not any(s in rest for s in "+~"):
            module = head
            break
    return f"_repos/{module}/{path}"


def _assert_canonical_source_key(source_key: str) -> None:
    """Assert that *source_key* is a workspace-relative POSIX key."""
    if source_key != _normalize_source_path(source_key):
        raise ValueError(f"non-canonical source key: {source_key!r}")


def _build_target_url(
    builder: Any,
    output_format: str,
    imagedir: str,
    docname: str,
    target_docname: str,
    anchor: str | None,
) -> str:
    """Build the link URL for a resolved definer diagram.

    In ``svg_obj`` mode the rendered SVG lives in the ``_images/`` directory,
    so URLs inside the SVG must be relative to ``_images/`` rather than the
    containing HTML page.  For inline ``svg``/``png`` the SVG is embedded in
    the page, so a page-relative URL is correct.  The optional section
    *anchor* is appended as a fragment.
    """
    if output_format == "svg_obj":
        target_uri = builder.get_target_uri(target_docname)
        url = os.path.relpath(target_uri, imagedir).replace("\\", "/")
    else:
        url = builder.get_relative_uri(docname, target_docname)
    if anchor:
        url += f"#{anchor}"
    return url


def _escape_plantuml_url(url: str) -> str:
    """Percent-encode characters significant in PlantUML URL syntax.

    PlantUML terminates ``url of X is [[...]]`` at the first ``]]``.  We also
    encode ``[``, spaces, and other characters that would confuse the PlantUML
    lexer.  The fragment (after ``#``) is encoded separately to preserve it.
    """
    # Characters that are safe to leave unencoded in a URL context. ``#`` is
    # deliberately excluded here and reintroduced only as the single fragment
    # separator, so literal hash payload is always encoded.
    _SAFE = "/:?&=@!$'()*+,;-._~"
    fragment_sep = url.find("#")
    if fragment_sep != -1:
        base = urllib.parse.quote(url[:fragment_sep], safe=_SAFE)
        frag = urllib.parse.quote(url[fragment_sep + 1 :], safe="-._~")
        # Keep a real fragment separator so generated SVG href remains valid.
        return f"{base}#{frag}"
    return urllib.parse.quote(url, safe=_SAFE)


# ---------------------------------------------------------------------------
# Links loading
# ---------------------------------------------------------------------------

_CallLink = tuple[int, str, list[str]]
_RefLink = tuple[int, str]


def _load_diagram_links(
    source_dir: Path,
) -> tuple[dict[str, dict[str, str]], dict[str, list[_CallLink]], dict[str, list[_RefLink]]]:
    """Read every ``diagram_links.json`` below *source_dir*.

    Files are read in sorted order; for a link given twice the first wins.

    Returns:
        element_links: ``{source_key → {alias → target_key}}``
        call_links:    ``{source_key → [(line, method, [target_keys])]}``
        ref_links:     ``{source_key → [(line, target_key)]}`` of ``arch-ref`` fragments
    """
    element_links: dict[str, dict[str, str]] = {}
    calls: dict[str, dict[tuple[int, str], list[str]]] = {}
    refs: dict[str, dict[int, str]] = {}

    for json_path in sorted(source_dir.rglob(_LINKS_FILE)):
        try:
            data = json.loads(json_path.read_text(encoding="utf-8"))
        except (json.JSONDecodeError, OSError) as exc:
            logger.warning("clickable_plantuml: failed to load %s: %s", json_path, exc)
            continue
        if data.get("version") != _LINKS_VERSION:
            logger.warning(
                "clickable_plantuml: %s has version %r, expected %d — skipped",
                json_path,
                data.get("version"),
                _LINKS_VERSION,
            )
            continue

        for link in data.get("element_links", []):
            source = _normalize_source_path(link["source"])
            element_links.setdefault(source, {}).setdefault(link["alias"], _normalize_source_path(link["target"]))
        for link in data.get("call_links", []):
            source = _normalize_source_path(link["source"])
            targets = [_normalize_source_path(target) for target in link["targets"]]
            calls.setdefault(source, {}).setdefault((link["line"], link["method"]), targets)
        for link in data.get("ref_links", []):
            source = _normalize_source_path(link["source"])
            target = _normalize_source_path(link["target"])
            refs.setdefault(source, {}).setdefault(link["line"], target)

    call_links = {
        source: [(line, method, targets) for (line, method), targets in sorted(by_call.items())]
        for source, by_call in calls.items()
    }
    ref_links = {source: sorted(by_line.items()) for source, by_line in refs.items()}
    logger.info(
        "clickable_plantuml: loaded links of %d diagram(s)",
        len(set(element_links) | set(call_links) | set(ref_links)),
    )
    return element_links, call_links, ref_links


def _links_digest(source_dir: Path) -> str:
    """Digest of every ``diagram_links.json`` below *source_dir*."""
    digest = hashlib.sha256()
    for json_path in sorted(source_dir.rglob(_LINKS_FILE)):
        try:
            content = json_path.read_bytes()
        except OSError:
            continue
        digest.update(json_path.relative_to(source_dir).as_posix().encode())
        digest.update(content)
    return digest.hexdigest()


def _source_keys(
    element_links: dict[str, dict[str, str]],
    call_links: dict[str, list[_CallLink]],
    ref_links: dict[str, list[_RefLink]],
) -> frozenset[str]:
    """Return every diagram that takes part in a link, as source or target."""
    keys: set[str] = set(element_links) | set(call_links) | set(ref_links)
    for links in element_links.values():
        keys.update(links.values())
    for links in call_links.values():
        for _, _, targets in links:
            keys.update(targets)
    for links in ref_links.values():
        keys.update(target for _, target in links)
    for key in keys:
        _assert_canonical_source_key(key)
    return frozenset(keys)


# ---------------------------------------------------------------------------
# UML injection
# ---------------------------------------------------------------------------

# Characters allowed in a bare (unquoted) PlantUML alias identifier.
_ALIAS_SAFE_RE = re.compile(r"^[\w.\-]+$")
# Any other code is written quoted; a quote or line break cannot be quoted.
_ALIAS_QUOTABLE_RE = re.compile(r'^[^"\r\n]+$')
# Matches the @enduml terminator line (used to inject url directives before it).
_ENDUML_RE = re.compile(r"^\s*@enduml\s*$", re.MULTILINE)


def _url_directive(alias: str, url: str) -> str | None:
    """Return the ``url of`` directive for *alias*, or ``None`` if it cannot be written."""
    if _ALIAS_SAFE_RE.match(alias):
        return f"url of {alias} is [[{url}]]"
    if _ALIAS_QUOTABLE_RE.match(alias):
        return f'url of "{alias}" is [[{url}]]'
    logger.warning("clickable_plantuml: alias %r cannot be written in a url directive — no link emitted", alias)
    return None


def _inject_links_into_uml(uml_content: str, links: dict[str, str]) -> str:
    """Append ``url of <alias> is [[url]]`` directives before ``@enduml``."""
    if not links:
        return uml_content

    directives = [d for alias, url in links.items() if (d := _url_directive(alias, url)) is not None]
    if not directives:
        return uml_content

    url_directives = "\n".join(directives)
    enduml_match = _ENDUML_RE.search(uml_content)
    if enduml_match:
        prefix = uml_content[: enduml_match.start()]
        if not prefix.endswith("\n"):
            prefix += "\n"
        return prefix + url_directives + "\n" + uml_content[enduml_match.start() :]
    return uml_content + "\n" + url_directives


# ---------------------------------------------------------------------------
# Call links
# ---------------------------------------------------------------------------


def _link_message_label(uml: str, line: int, method: str, url: str, tooltip: str | None) -> str:
    """Return *uml* with the label of the message on 1-based *line* wrapped in ``[[url label]]``.

    The line stays unchanged unless it is a message whose label names
    *method* and holds no link yet (guard against a stale links file).
    """
    lines = uml.split("\n")
    if not 1 <= line <= len(lines):
        return uml
    split = split_message_label(lines[line - 1])
    if split is None:
        return uml
    prefix, label = split
    if "[[" in label or "]]" in label or not names_method(label, method):
        return uml
    lines[line - 1] = f"{prefix} {linked_label(url, label, tooltip)}"
    return "\n".join(lines)


def _resolve_calls(links: list[_CallLink], url_for: Callable[[str], str | None]) -> list[CallLink]:
    """Return line, method, URL and tooltip of each call with a detail diagram in a document.

    The first such detail gets the link; when several diagrams refine the call the
    tooltip names all of them.
    """
    calls = []
    for line, method, targets in links:
        details = [(target, url) for target in targets if (url := url_for(target)) is not None]
        if not details:
            continue
        names = ", ".join(PurePosixPath(detail).stem for detail, _ in details)
        tooltip = f"Refined by: {names}" if len(details) > 1 and "}" not in names else None
        calls.append((line, method, _escape_plantuml_url(details[0][1]), tooltip))
    return calls


def _link_calls(uml: str, calls: list[CallLink]) -> str:
    """Link each call label of a sequence diagram to its detail diagram."""
    for line, method, url, tooltip in calls:
        uml = _link_message_label(uml, line, method, url, tooltip)
    return uml


# A single-line ``ref over <participants> : score-window-end`` marker.
_WINDOW_END_RE = re.compile(
    r"^[ \t]*ref[ \t]+over[ \t]+[^:\n]+:[ \t]*score-window-end[ \t]*$\n?", re.MULTILINE | re.IGNORECASE
)


def _link_refs(uml: str, links: list[_RefLink], url_for: Callable[[str], str | None]) -> str:
    """Link each ``arch-ref`` fragment of a sequence diagram to the diagram it names."""
    for line, target in links:
        if (url := url_for(target)) is not None:
            uml = link_ref_text(uml, line, _escape_plantuml_url(url))
    return uml


def _hide_window_end_markers(uml: str) -> str:
    """Remove the ``score-window-end`` markers, which only the validation reads.

    Must run after linking, which addresses lines of the original diagram.
    """
    return _WINDOW_END_RE.sub("", uml)


_PAGE_ANCHOR_LINK_RE = re.compile(r"\[\[#(?=[^\s\]{}])")


def _link_page_anchors(uml: str, page_url: str) -> str:
    """Point each ``[[#anchor]]`` link at the anchor on the page embedding the diagram.

    *page_url* is the URL of that page as the rendered diagram resolves it.
    """
    if not page_url:
        return uml
    return _PAGE_ANCHOR_LINK_RE.sub(lambda _: f"[[{_escape_plantuml_url(page_url)}#", uml)


# ---------------------------------------------------------------------------
# Drawn diagrams
# ---------------------------------------------------------------------------


class score_svg(nodes.General, nodes.Element):
    """A diagram whose SVG is already drawn and linked."""


def _find_drawn_svgs(srcdir: Path) -> dict[str, str]:
    """Return the drawn SVG of each diagram of the source tree, keyed by the diagram's real path.

    The real path, because Sphinx resolves symlinks: the node of a diagram staged as one
    points at its origin, where no SVG stands.
    """
    drawn: dict[str, str] = {}
    for directory, subdirectories, files in os.walk(srcdir, followlinks=True):
        subdirectories.sort()
        for name in sorted(files):
            if not name.endswith(f".puml{_SVG_SUFFIX}"):
                continue
            svg = Path(directory, name)
            diagram = svg.with_name(name.removesuffix(_SVG_SUFFIX))
            if diagram.is_file():
                drawn.setdefault(os.path.realpath(diagram), svg.relative_to(srcdir).as_posix())
    return drawn


def _svg_path(app: Sphinx, node: nodes.Node) -> str | None:
    """Return the drawn SVG of the diagram of *node*, relative to the source root, if there is one."""
    filename = node.get("filename", "")
    if not filename:
        return None
    diagram = os.path.join(app.srcdir, node.get("incdir", ""), filename)
    return getattr(app.env, _ENV_DRAWN_SVGS, {}).get(os.path.realpath(diagram))


def _output_format(app: Sphinx, node: nodes.Node) -> str:
    """Return the ``plantuml_output_format`` of *node*: its ``html_format`` option, else the configured one."""
    return node.get("html_format", getattr(app.config, "plantuml_output_format", "png"))


def _drawn_svg(app: Sphinx, node: nodes.Node) -> bytes | None:
    """Return the SVG drawn ahead for the diagram of *node*, or None if Sphinx draws it.

    It stands for the ``svg_obj`` format of the hermetic PlantUML command only.
    """
    if _output_format(app, node) != "svg_obj":
        return None
    hermetic = getattr(app.config, "score_plantuml_command", "")
    if not hermetic or getattr(app.config, "plantuml", "") != hermetic:
        return None
    path = _svg_path(app, node)
    return (Path(app.srcdir, path).read_bytes() or None) if path else None


def visit_score_svg(translator: Any, node: score_svg) -> None:
    """Write the SVG of *node* to the images and embed it."""
    data = node["svg"]
    # Named by content: a reused output directory never serves stale links.
    name = f"score-{hashlib.sha256(data).hexdigest()[:20]}.svg"
    target = Path(translator.builder.outdir, translator.builder.imagedir, name)
    target.parent.mkdir(parents=True, exist_ok=True)
    partial = target.with_name(f"{name}.{os.getpid()}")  # parallel writers
    partial.write_bytes(data)
    partial.replace(target)
    style = translator.encode(node["svg_style"])
    url = posixpath.join(translator.builder.imgpath, name)
    translator.body.append(translator.starttag(node, "p", CLASS="plantuml"))
    translator.body.append(f'<object data="{url}" type="image/svg+xml" style="{style}"></object></p>\n')
    raise nodes.SkipNode


# ---------------------------------------------------------------------------
# plantuml node class (cached import)
# ---------------------------------------------------------------------------


@functools.lru_cache(maxsize=1)
def _get_plantuml_node_class() -> type | None:
    """Import the plantuml node class, returning ``None`` if unavailable."""
    try:
        from sphinxcontrib.plantuml import plantuml as PlantumlNode  # type: ignore[import-not-found]  # pylint: disable=import-outside-toplevel

        return PlantumlNode  # type: ignore[return-value]
    except ImportError:
        return None


# ---------------------------------------------------------------------------
# Node filename normalisation
# ---------------------------------------------------------------------------


def _compute_workspace_offset(srcdir: str, source_keys: set[str]) -> str:
    """Compute the absolute prefix used to derive canonical source keys.

    This runs once during ``builder-inited``. The returned prefix is removed
    from absolute PlantUML node paths to obtain exact workspace-relative keys.
    """
    srcdir_posix = PurePosixPath(os.path.normpath(srcdir)).as_posix()
    best_parent = ""

    for key in source_keys:
        _assert_canonical_source_key(key)
        parent = str(PurePosixPath(key).parent)
        if parent in ("", "."):
            continue
        if srcdir_posix == parent or srcdir_posix.endswith("/" + parent):
            if len(parent) > len(best_parent):
                best_parent = parent

    if not best_parent:
        return srcdir_posix
    if srcdir_posix == best_parent:
        return srcdir_posix
    return srcdir_posix[: -(len(best_parent) + 1)]


def _is_tail(shorter: tuple[str, ...], longer: tuple[str, ...]) -> bool:
    return len(longer) >= len(shorter) and longer[len(longer) - len(shorter) :] == shorter


class _SourceKeyIndex:
    """Source keys with their staged path parts, by the last part: a suffix match needs the same one."""

    def __init__(self, source_keys: Collection[str]) -> None:
        self.source_keys = source_keys
        self._by_name: dict[str, list[tuple[str, tuple[str, ...]]]] = {}
        for key in source_keys:
            parts = PurePosixPath(_staged_path(key)).parts
            if parts:
                self._by_name.setdefault(parts[-1], []).append((key, parts))

    def matches(self, path_parts: tuple[str, ...]) -> list[tuple[str, tuple[str, ...]]]:
        """Return the keys whose staged path is a tail of *path_parts* or has it as a tail."""
        if not path_parts:
            return []
        candidates = self._by_name.get(path_parts[-1], [])
        return [entry for entry in candidates if _is_tail(entry[1], path_parts) or _is_tail(path_parts, entry[1])]


_source_key_index: _SourceKeyIndex | None = None


def _index_of(source_keys: Collection[str]) -> _SourceKeyIndex:
    """Return the index of *source_keys*; the last one is kept, as a build uses a single collection."""
    global _source_key_index
    if _source_key_index is None or _source_key_index.source_keys is not source_keys:
        _source_key_index = _SourceKeyIndex(source_keys)
    return _source_key_index


def _unique_suffix_source_key(path_value: str, source_keys: Collection[str]) -> str | None:
    """Return the single canonical source key that is a path-suffix match, or ``None``.

    Used only as a safe fallback for symlinked/absolute staging layouts where
    the exact workspace-offset prefix match fails, and for files of other
    repositories, which stage at ``_repos/<module>/<path>`` (see
    [`_staged_path`][]) whatever their real location. A match is only trusted
    when it is *unique*: zero or multiple candidates return ``None`` rather
    than guessing (safe over wrong), so this can never introduce the
    basename-collision ambiguity the exact-match path is designed to avoid.
    A file of another repository and one of the main repository may share a
    repository-relative path; the staged path of the first is the longer match,
    so the longest staged path wins when it is unique.
    """
    canonical_path = _normalize_source_path(path_value)
    if canonical_path in source_keys:
        return canonical_path
    matches = _index_of(source_keys).matches(PurePosixPath(canonical_path).parts)
    if not matches:
        return None
    longest = max(len(parts) for _, parts in matches)
    best = [key for key, parts in matches if len(parts) == longest]
    if len(best) == 1:
        return best[0]
    return None


def _node_source_key(node: nodes.Node, srcdir: str, workspace_offset: str, source_keys: set[str]) -> str | None:
    """Return the canonical workspace-relative key for a plantuml *node*.

    ``sphinxcontrib.plantuml`` stores the diagram location on the node as
    ``incdir`` (directory relative to Sphinx's source root) plus ``filename``
    (bare basename).  Resolution has two tiers, both deterministic:

    1. **Exact match** – both the node path and ``workspace_offset`` are
       resolved via ``os.path.realpath`` and the workspace-offset prefix is
       stripped; the remainder must equal a canonical source key exactly.
    2. **Unique suffix match** – a safe fallback for symlinked/absolute
       staging layouts and for files of other repositories (key
       ``../<repo>/<path>``, staged at ``_repos/<module>/<path>``, see
       [`_unique_suffix_source_key`][]): only used when exactly one canonical
       source key shares a path suffix with the node's path, never a
       best-effort guess among several candidates.

    There is no ambiguous/basename-overlap fallback: when neither tier yields
    a unique answer, this returns ``None`` rather than guessing, so
    same-basename diagrams in different packages never silently mislink.

    Returns ``None`` when the node carries no filename, or no tier above
    resolves to a unique canonical key in ``source_keys``.
    """
    filename: str = node.get("filename", "")
    if not filename:
        return None
    srcdir = os.fspath(srcdir)
    incdir: str = node.get("incdir", "")
    node_abs = PurePosixPath(os.path.normpath(os.path.join(srcdir, incdir, filename))).as_posix()

    workspace_offset = PurePosixPath(os.path.realpath(os.fspath(workspace_offset))).as_posix()
    node_abs_real = PurePosixPath(os.path.realpath(node_abs)).as_posix()

    workspace_offset = workspace_offset.rstrip("/")
    if node_abs_real.startswith(workspace_offset + "/"):
        source_key = _normalize_source_path(node_abs_real[len(workspace_offset) + 1 :])
        if source_key in source_keys:
            _assert_canonical_source_key(source_key)
            return source_key

    candidate_paths = list(
        dict.fromkeys(
            (
                node_abs,
                node_abs_real,
                os.path.normpath(os.path.join(incdir, filename)),
            )
        )
    )
    for candidate_path in candidate_paths:
        source_key = _unique_suffix_source_key(candidate_path, source_keys)
        if source_key is not None:
            _assert_canonical_source_key(source_key)
            return source_key

    return None


# ---------------------------------------------------------------------------
# Sphinx event handlers
# ---------------------------------------------------------------------------


def on_config_inited(app: Sphinx, config: Any) -> None:
    """Make a change of the links a config change: Sphinx then re-reads all documents."""
    source_dir = Path(app.srcdir)
    if source_dir.exists():
        config.clickable_plantuml_links_digest = _links_digest(source_dir)


def on_builder_inited(app: Sphinx) -> None:
    """Load the diagram links once."""
    if app.builder.format != "html":
        return

    source_dir = Path(app.srcdir)
    if not source_dir.exists():
        logger.info("clickable_plantuml: srcdir does not exist — no links loaded")
        return

    setattr(app.env, _ENV_DRAWN_SVGS, _find_drawn_svgs(source_dir))

    element_links, call_links, ref_links = _load_diagram_links(source_dir)
    source_keys = _source_keys(element_links, call_links, ref_links)
    if not source_keys:
        logger.info("clickable_plantuml: no %s found — diagrams stay without links", _LINKS_FILE)
        return

    setattr(app.env, _ENV_WORKSPACE_OFFSET, _compute_workspace_offset(app.srcdir, set(source_keys)))
    setattr(app.env, _ENV_ELEMENT_LINKS, element_links)
    setattr(app.env, _ENV_CALL_LINKS, call_links)
    setattr(app.env, _ENV_REF_LINKS, ref_links)
    setattr(app.env, _ENV_SOURCE_KEYS, source_keys)
    _index_of(source_keys)  # built here, so forked readers inherit it
    setattr(app.env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {})


def on_doctree_read(app: Sphinx, doctree: nodes.document) -> None:
    """Record which docname (and section anchor) contains which diagram.

    Each diagram is registered under its canonical workspace-relative key (a
    ``source``/``target`` of ``diagram_links.json`` matched to the node's
    absolute path).
    """
    PlantumlNode = _get_plantuml_node_class()
    if PlantumlNode is None:
        return

    if app.builder.format != "html":
        return

    # A drawn SVG that changes makes the page outdated.
    for node in doctree.findall(PlantumlNode):
        if path := _svg_path(app, node):
            app.env.note_dependency(path)

    source_keys: frozenset[str] = getattr(app.env, _ENV_SOURCE_KEYS, frozenset())
    if not source_keys:
        return

    workspace_offset: str = getattr(app.env, _ENV_WORKSPACE_OFFSET, app.srcdir)
    puml_docnames: dict[str, tuple[str, str | None]] = getattr(app.env, _ENV_PUML_DOCNAMES, {})
    unlinked_counts_by_doc: dict[str, int] = getattr(app.env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {})

    # Recomputed per (re-)read of this docname so a rebuild does not double-count.
    doc_unlinked_count = 0

    for node in doctree.findall(PlantumlNode):
        key = _node_source_key(node, app.srcdir, workspace_offset, source_keys)
        if not key:
            logger.debug(
                "clickable_plantuml: plantuml node in '%s' has no resolvable source path — skipped",
                app.env.docname,
            )
            doc_unlinked_count += 1
            continue
        if key in puml_docnames and puml_docnames[key][0] != app.env.docname:
            logger.warning(
                "clickable_plantuml: diagram '%s' found in both '%s' and '%s' — last wins (path collision)",
                key,
                puml_docnames[key][0],
                app.env.docname,
            )
        anchor = _find_parent_section_id(node)
        puml_docnames[key] = (app.env.docname, anchor)

    if doc_unlinked_count:
        unlinked_counts_by_doc[app.env.docname] = doc_unlinked_count
    else:
        unlinked_counts_by_doc.pop(app.env.docname, None)

    setattr(app.env, _ENV_PUML_DOCNAMES, puml_docnames)
    setattr(app.env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, unlinked_counts_by_doc)


def on_build_finished(app: Sphinx, exception: Exception | None) -> None:
    """Emit an aggregate info log for plantuml nodes that are in no link."""
    if app.builder.format != "html" or exception is not None:
        return

    unlinked_counts_by_doc: dict[str, int] = getattr(app.env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {})
    total = sum(unlinked_counts_by_doc.values())
    if total:
        logger.info(
            "clickable_plantuml: %d plantuml nodes are in no diagram link",
            total,
        )


def on_doctree_resolved(app: Sphinx, doctree: nodes.document, docname: str) -> None:
    """Write the element, call and ``arch-ref`` links of each diagram.

    A plantuml node with a drawn SVG becomes a ``score_svg`` node with the linked SVG.
    Of the others the source gets the links, and loses the ``score-window-end`` markers.

    The URL base depends on the ``plantuml_output_format`` of the diagram, its ``html_format``
    option or else the configured one:

    * ``svg_obj`` – the rendered SVG lives in the ``_images/`` directory and is
      embedded via ``<object>``; ``<a href>`` targets inside the SVG resolve
      relative to ``_images/``, so the URL is
      ``os.path.relpath(target_uri, imagedir)``.
    * inline ``svg`` / ``png`` – the link resolves relative to the containing
      HTML page, so the URL is
      ``app.builder.get_relative_uri(docname, target_docname)``.
    """
    if app.builder.format != "html":
        return

    PlantumlNode = _get_plantuml_node_class()
    if PlantumlNode is None:
        return

    source_keys: frozenset[str] = getattr(app.env, _ENV_SOURCE_KEYS, frozenset())
    element_links: dict[str, dict[str, str]] = getattr(app.env, _ENV_ELEMENT_LINKS, {})
    call_links: dict[str, list[_CallLink]] = getattr(app.env, _ENV_CALL_LINKS, {})
    ref_links: dict[str, list[_RefLink]] = getattr(app.env, _ENV_REF_LINKS, {})
    workspace_offset: str = getattr(app.env, _ENV_WORKSPACE_OFFSET, app.srcdir)
    puml_docnames: dict[str, tuple[str, str | None]] = getattr(app.env, _ENV_PUML_DOCNAMES, {})
    imagedir = getattr(app.builder, "imagedir", "_images")

    modified_count = 0
    for node in list(doctree.findall(PlantumlNode)):
        output_format = _output_format(app, node)
        page_url = _build_target_url(app.builder, output_format, imagedir, docname, docname, None)

        def url_for(target: str, output_format: str = output_format) -> str | None:
            target_info = puml_docnames.get(target)
            if target_info is None:
                logger.debug("clickable_plantuml: diagram '%s' is in no document — no link", target)
                return None
            return _build_target_url(app.builder, output_format, imagedir, docname, *target_info)

        uml = node.get("uml", "")
        source_key = _node_source_key(node, app.srcdir, workspace_offset, source_keys) if source_keys else None
        elements = {
            alias: _escape_plantuml_url(url)
            for alias, target in element_links.get(source_key, {}).items()
            if (url := url_for(target)) is not None
        }
        calls = _resolve_calls(call_links.get(source_key, []), url_for)
        refs = ref_links.get(source_key, [])

        svg = _drawn_svg(app, node)
        if svg is not None:
            ref_urls = {line: _escape_plantuml_url(url) for line, target in refs if (url := url_for(target))}
            linked = link_svg(
                svg,
                elements,
                calls,
                ref_urls,
                _escape_plantuml_url(page_url) if page_url else "",
                start_line(uml),
            )
            for link in linked.unmatched:
                logger.warning(
                    "clickable_plantuml: %s: no link for %s",
                    source_key or os.path.join(node.get("incdir", ""), node["filename"]),
                    link,
                    location=docname,
                    type="clickable_plantuml",
                    subtype="link",
                )
            node.replace_self(score_svg("", **node.attributes, svg=linked.data, svg_style=linked.style))
            continue

        linked_uml = _inject_links_into_uml(uml, elements)
        linked_uml = _link_calls(linked_uml, calls)
        linked_uml = _link_refs(linked_uml, refs, url_for)
        linked_uml = _link_page_anchors(linked_uml, page_url)
        linked_uml = _hide_window_end_markers(linked_uml)
        if linked_uml != uml:
            node["uml"] = linked_uml
            modified_count += 1

    if modified_count:
        logger.debug(
            "clickable_plantuml: injected links into %d diagram(s) on '%s'",
            modified_count,
            docname,
        )


def on_env_purge_doc(app: Sphinx, env: Any, docname: str) -> None:
    """Remove stale entries when a document is re-read (incremental builds)."""
    puml_docnames: dict[str, tuple[str, str | None]] = getattr(env, _ENV_PUML_DOCNAMES, {})
    keys_to_remove = [k for k, (dn, _) in puml_docnames.items() if dn == docname]
    for k in keys_to_remove:
        del puml_docnames[k]

    unlinked_counts_by_doc: dict[str, int] = getattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {})
    unlinked_counts_by_doc.pop(docname, None)


def on_env_merge_info(app: Sphinx, env: Any, docnames: set[str], other: Any) -> None:
    """Merge diagram location data from parallel read sub-processes."""
    puml_docnames: dict[str, tuple[str, str | None]] = getattr(env, _ENV_PUML_DOCNAMES, {})
    other_map: dict[str, tuple[str, str | None]] = getattr(other, _ENV_PUML_DOCNAMES, {})
    puml_docnames.update(other_map)
    setattr(env, _ENV_PUML_DOCNAMES, puml_docnames)

    unlinked_counts_by_doc: dict[str, int] = getattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {})
    other_unlinked_counts_by_doc: dict[str, int] = getattr(other, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {})
    unlinked_counts_by_doc.update(other_unlinked_counts_by_doc)
    setattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, unlinked_counts_by_doc)


def setup(app: Sphinx) -> dict[str, Any]:
    """Register the extension with Sphinx."""
    app.add_config_value("clickable_plantuml_links_digest", "", "env")
    # Set by rules_score to its hermetic `plantuml` command.
    app.add_config_value("score_plantuml_command", "", "")
    app.add_node(score_svg, html=(visit_score_svg, None))
    app.connect("config-inited", on_config_inited)
    app.connect("builder-inited", on_builder_inited)
    app.connect("doctree-read", on_doctree_read)
    app.connect("doctree-resolved", on_doctree_resolved)
    app.connect("env-purge-doc", on_env_purge_doc)
    app.connect("env-merge-info", on_env_merge_info)
    app.connect("build-finished", on_build_finished)

    return {
        "version": "6.0",
        "parallel_read_safe": True,
        "parallel_write_safe": True,
    }
