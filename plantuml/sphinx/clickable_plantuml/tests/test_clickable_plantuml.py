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
"""Unit tests for the clickable_plantuml Sphinx extension helpers."""

from __future__ import annotations

import json
import logging
import os
from pathlib import Path
from types import SimpleNamespace

import pytest
from docutils import nodes
from puml_source import link_ref_text, names_method

import clickable_plantuml as clickable_plantuml_module
from clickable_plantuml import (
    _ENV_CALL_LINKS,
    _ENV_ELEMENT_LINKS,
    _ENV_PUML_DOCNAMES,
    _ENV_REF_LINKS,
    _ENV_SOURCE_KEYS,
    _ENV_UNLINKED_NODE_COUNTS_BY_DOC,
    _ENV_WORKSPACE_OFFSET,
    _build_target_url,
    _escape_plantuml_url,
    _hide_window_end_markers,
    _inject_links_into_uml,
    _link_message_label,
    _link_page_anchors,
    _link_refs,
    _links_digest,
    _load_diagram_links,
    _node_source_key,
    _source_keys,
    _staged_path,
    _unique_suffix_source_key,
    on_build_finished,
    on_builder_inited,
    on_config_inited,
    on_doctree_read,
    on_doctree_resolved,
    on_env_merge_info,
    on_env_purge_doc,
)


def _write_links(
    directory: Path,
    element_links: list[dict[str, str]] | None = None,
    call_links: list[dict[str, object]] | None = None,
    ref_links: list[dict[str, object]] | None = None,
    version: int = 1,
) -> None:
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "diagram_links.json").write_text(
        json.dumps(
            {
                "version": version,
                "element_links": element_links or [],
                "call_links": call_links or [],
                "ref_links": ref_links or [],
            }
        ),
        encoding="utf-8",
    )


# ---------------------------------------------------------------------------
# links loading
# ---------------------------------------------------------------------------


def test_load_diagram_links_reads_element_and_call_links(tmp_path: Path) -> None:
    _write_links(
        tmp_path / "de",
        element_links=[{"source": "/pkg/overview.puml", "alias": "Proxy", "target": "pkg/proxy.puml"}],
        call_links=[{"source": "pkg/seq.puml", "line": 3, "method": "Get", "targets": ["pkg/a.puml", "pkg/b.puml"]}],
    )

    element_links, call_links, ref_links = _load_diagram_links(tmp_path)

    assert element_links == {"pkg/overview.puml": {"Proxy": "pkg/proxy.puml"}}
    assert call_links == {"pkg/seq.puml": [(3, "Get", ["pkg/a.puml", "pkg/b.puml"])]}
    assert ref_links == {}
    assert _source_keys(element_links, call_links, ref_links) == {
        "pkg/overview.puml",
        "pkg/proxy.puml",
        "pkg/seq.puml",
        "pkg/a.puml",
        "pkg/b.puml",
    }


def test_load_diagram_links_reads_ref_links(tmp_path: Path) -> None:
    _write_links(
        tmp_path / "de",
        ref_links=[
            {"source": "pkg/seq.puml", "line": 9, "target": "pkg/getter.puml"},
            {"source": "pkg/seq.puml", "line": 5, "target": "pkg/setter.puml"},
        ],
    )

    element_links, call_links, ref_links = _load_diagram_links(tmp_path)

    assert call_links == {}
    assert ref_links == {"pkg/seq.puml": [(5, "pkg/setter.puml"), (9, "pkg/getter.puml")]}
    assert _source_keys(element_links, call_links, ref_links) == {"pkg/seq.puml", "pkg/setter.puml", "pkg/getter.puml"}


def test_load_diagram_links_reads_files_without_ref_links(tmp_path: Path) -> None:
    (tmp_path / "de").mkdir()
    (tmp_path / "de" / "diagram_links.json").write_text(
        json.dumps({"version": 1, "element_links": [], "call_links": []}), encoding="utf-8"
    )

    assert _load_diagram_links(tmp_path) == ({}, {}, {})


def test_load_diagram_links_merges_files_first_wins(tmp_path: Path) -> None:
    _write_links(
        tmp_path / "a",
        element_links=[{"source": "pkg/o.puml", "alias": "P", "target": "pkg/first.puml"}],
    )
    _write_links(
        tmp_path / "b",
        element_links=[
            {"source": "pkg/o.puml", "alias": "P", "target": "pkg/second.puml"},
            {"source": "pkg/o.puml", "alias": "Q", "target": "pkg/q.puml"},
        ],
    )

    element_links, _, _ = _load_diagram_links(tmp_path)

    assert element_links == {"pkg/o.puml": {"P": "pkg/first.puml", "Q": "pkg/q.puml"}}


def test_load_diagram_links_skips_unknown_version(tmp_path: Path, caplog: pytest.LogCaptureFixture) -> None:
    _write_links(tmp_path, element_links=[{"source": "a.puml", "alias": "A", "target": "b.puml"}], version=2)

    caplog.set_level(logging.WARNING)
    assert _load_diagram_links(tmp_path) == ({}, {}, {})
    assert "expected 1" in caplog.text


def test_builder_inited_without_links_file_loads_nothing(tmp_path: Path) -> None:
    env = SimpleNamespace()
    app = SimpleNamespace(builder=SimpleNamespace(format="html"), srcdir=str(tmp_path), env=env)

    on_builder_inited(app)

    assert not hasattr(env, _ENV_SOURCE_KEYS)


def test_builder_inited_builds_the_suffix_index_once(tmp_path: Path) -> None:
    _write_links(tmp_path / "de", element_links=[{"source": "pkg/a.puml", "alias": "A", "target": "pkg/b.puml"}])
    env = SimpleNamespace()
    app = SimpleNamespace(builder=SimpleNamespace(format="html"), srcdir=str(tmp_path), env=env)

    on_builder_inited(app)

    index = clickable_plantuml_module._source_key_index
    assert index is not None
    assert index.source_keys is getattr(env, _ENV_SOURCE_KEYS)
    assert clickable_plantuml_module._index_of(getattr(env, _ENV_SOURCE_KEYS)) is index


def test_links_digest_changes_with_the_links(tmp_path: Path) -> None:
    empty = _links_digest(tmp_path)
    _write_links(tmp_path / "de", call_links=[{"source": "a.puml", "line": 3, "method": "Get", "targets": ["b.puml"]}])
    with_call = _links_digest(tmp_path)
    _write_links(tmp_path / "de", call_links=[])
    without_call = _links_digest(tmp_path)

    assert len({empty, with_call, without_call}) == 3
    assert _links_digest(tmp_path) == without_call


def test_config_inited_sets_the_links_digest(tmp_path: Path) -> None:
    _write_links(tmp_path / "de")
    config = SimpleNamespace(clickable_plantuml_links_digest="")
    app = SimpleNamespace(srcdir=str(tmp_path))

    on_config_inited(app, config)

    assert config.clickable_plantuml_links_digest == _links_digest(tmp_path)


# ---------------------------------------------------------------------------
# node source-key resolution (strict exact matching)
# ---------------------------------------------------------------------------


def test_node_source_key_same_basename_stays_distinct() -> None:
    node = {
        "filename": "proxy.puml",
        "incdir": "pkg/b",
    }

    key = _node_source_key(
        node,
        "/workspace",
        "/workspace",
        {"pkg/a/proxy.puml", "pkg/b/proxy.puml"},
    )

    assert key == "pkg/b/proxy.puml"


@pytest.mark.parametrize(
    "node",
    [
        {"filename": "stray.puml", "incdir": "pkg/b"},
        {"incdir": "pkg/b"},
    ],
)
def test_node_source_key_returns_none_for_unresolvable_nodes(
    node: dict[str, str],
) -> None:
    key = _node_source_key(
        node,
        "/workspace",
        "/workspace",
        {"pkg/a/proxy.puml"},
    )

    assert key is None


def test_node_source_key_resolves_symlinked_srcdir(tmp_path: Path) -> None:
    real_root = tmp_path / "real_root"
    (real_root / "pkg").mkdir(parents=True)
    (real_root / "pkg" / "proxy.puml").write_text("@startuml\n@enduml\n", encoding="utf-8")

    srcdir_link = tmp_path / "srcdir_link"
    os.symlink(real_root, srcdir_link)

    node = {
        "filename": "proxy.puml",
        "incdir": "pkg",
    }

    key = _node_source_key(
        node,
        str(srcdir_link),
        str(real_root),
        {"pkg/proxy.puml"},
    )

    assert key == "pkg/proxy.puml"


def test_node_source_key_resolves_unique_suffix_match() -> None:
    node = {
        "filename": "static_design.puml",
        "incdir": "architectural_design",
    }

    key = _node_source_key(
        node,
        "/workspace/synthetic_src",
        "/workspace/synthetic_src",
        {
            "bazel/rules/rules_score/examples/seooc/safety_software_seooc_example_index/architectural_design/static_design.puml",
        },
    )

    assert (
        key
        == "bazel/rules/rules_score/examples/seooc/safety_software_seooc_example_index/architectural_design/static_design.puml"
    )


def test_node_source_key_resolves_absolute_incdir_unique_suffix() -> None:
    node = {
        "filename": "static_design.puml",
        "incdir": "/tmp/sandbox/work/src/architectural_design",
    }

    key = _node_source_key(
        node,
        "/workspace/synthetic_src",
        "/workspace/synthetic_src",
        {
            "architectural_design/static_design.puml",
        },
    )

    assert key == "architectural_design/static_design.puml"


def test_node_source_key_returns_none_for_inconclusive_basename_overlap() -> None:
    # Two candidates share the node's basename but neither is a unique path
    # suffix match; the removed "best overlap" heuristic used to guess one of
    # them, but that contradicted the "safe over wrong" contract, so this
    # must now return None rather than silently picking a candidate.
    node = {
        "filename": "static_design.puml",
        "incdir": "architectural_design",
    }

    key = _node_source_key(
        node,
        "/workspace/seooc/safety_software_seooc_example_doc",
        "/workspace/seooc/safety_software_seooc_example_doc",
        {
            "bazel/rules/rules_score/examples/seooc/design/static_design.puml",
            "bazel/rules/rules_score/examples/some_other_library/static_design.puml",
        },
    )

    assert key is None


def test_node_source_key_does_not_reuse_the_suffix_index_of_other_source_keys() -> None:
    node = {"filename": "a.puml", "incdir": "pkg"}
    srcdir = "/workspace/doc"

    first = _node_source_key(node, srcdir, srcdir, {"x/pkg/a.puml", "x/pkg/b.puml"})
    second = _node_source_key(node, srcdir, srcdir, {"y/pkg/a.puml", "y/pkg/b.puml"})

    assert (first, second) == ("x/pkg/a.puml", "y/pkg/a.puml")


def test_unique_suffix_source_key_ignores_an_empty_path() -> None:
    assert _unique_suffix_source_key(".", {"pkg/a.puml", "b.puml"}) is None


def test_node_source_key_returns_none_for_tied_basename_overlap() -> None:
    node = {
        "filename": "same.puml",
        "incdir": "x",
    }

    key = _node_source_key(
        node,
        "/workspace/root",
        "/workspace/root",
        {
            "a/same.puml",
            "b/same.puml",
        },
    )

    assert key is None


@pytest.mark.parametrize(
    ("source_key", "staged"),
    [
        ("pkg/a.puml", "pkg/a.puml"),
        ("../dep+/pkg/a.puml", "_repos/dep/pkg/a.puml"),
        ("../dep+1.2.3/pkg/a.puml", "_repos/dep/pkg/a.puml"),
        ("../dep~1.2.3/pkg/a.puml", "_repos/dep/pkg/a.puml"),
        ("../dep++ext+repo/pkg/a.puml", "_repos/dep++ext+repo/pkg/a.puml"),
    ],
)
def test_staged_path_of_source_key(source_key: str, staged: str) -> None:
    assert _staged_path(source_key) == staged


def test_node_source_key_resolves_file_of_other_repository(tmp_path: Path) -> None:
    # The staged file links to a repository outside the workspace, as a
    # `local_path_override` does; its real path carries neither the key nor the repository name.
    workspace = tmp_path / "execroot" / "_main"
    srcdir = workspace / "bin" / "doc"
    staged_dir = srcdir / "dynamic" / "_repos" / "dep" / "design"
    staged_dir.mkdir(parents=True)
    remote = tmp_path / "checkout" / "design"
    remote.mkdir(parents=True)
    (remote / "seq.puml").write_text("@startuml\n@enduml\n", encoding="utf-8")
    os.symlink(remote / "seq.puml", staged_dir / "seq.puml")
    source_keys = {"../dep+/design/seq.puml", "../other+/design/seq.puml", "pkg/seq.puml"}

    node = {"filename": "seq.puml", "incdir": "dynamic/_repos/dep/design"}

    assert _node_source_key(node, str(srcdir), str(workspace), source_keys) == "../dep+/design/seq.puml"


def test_node_source_key_keeps_files_of_two_repositories_apart() -> None:
    source_keys = {"../dep+/design/seq.puml", "../other+/design/seq.puml"}

    assert (
        _node_source_key({"filename": "seq.puml", "incdir": "v/_repos/other/design"}, "/ws", "/ws", source_keys)
        == "../other+/design/seq.puml"
    )
    assert _node_source_key({"filename": "seq.puml", "incdir": "v/design"}, "/ws", "/ws", source_keys) is None


def test_node_source_key_keeps_main_and_other_repository_file_of_one_path_apart(tmp_path: Path) -> None:
    # Both repositories hold `pkg/seq.puml`; the file of the other one links to a
    # checkout whose real path ends in the main repository's key.
    workspace = tmp_path / "execroot" / "_main"
    srcdir = workspace / "bin" / "doc"
    (srcdir / "dynamic" / "_repos" / "dep" / "pkg").mkdir(parents=True)
    (srcdir / "dynamic" / "pkg").mkdir(parents=True)
    remote = tmp_path / "external" / "dep+" / "pkg"
    remote.mkdir(parents=True)
    (remote / "seq.puml").write_text("@startuml\n@enduml\n", encoding="utf-8")
    os.symlink(remote / "seq.puml", srcdir / "dynamic" / "_repos" / "dep" / "pkg" / "seq.puml")
    source_keys = {"../dep+/pkg/seq.puml", "pkg/seq.puml"}

    dep = {"filename": "seq.puml", "incdir": "dynamic/_repos/dep/pkg"}
    main = {"filename": "seq.puml", "incdir": "dynamic/pkg"}
    assert _node_source_key(dep, str(srcdir), str(workspace), source_keys) == "../dep+/pkg/seq.puml"
    assert _node_source_key(main, str(srcdir), str(workspace), source_keys) == "pkg/seq.puml"


def test_doctree_read_unknown_node_is_debug_only(
    caplog: pytest.LogCaptureFixture,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    class _FakePlantumlNode(nodes.Element):
        pass

    monkeypatch.setattr(
        clickable_plantuml_module,
        "_get_plantuml_node_class",
        lambda: _FakePlantumlNode,
    )

    node = _FakePlantumlNode()
    node["filename"] = "stray.puml"
    node["incdir"] = "pkg/b"
    doctree = nodes.document("", "")
    doctree += node

    env = SimpleNamespace(docname="index")
    setattr(env, _ENV_SOURCE_KEYS, frozenset({"pkg/a/proxy.puml"}))
    setattr(env, _ENV_WORKSPACE_OFFSET, "/workspace")
    setattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {})

    app = SimpleNamespace(
        builder=SimpleNamespace(format="html"),
        srcdir="/workspace",
        env=env,
    )

    caplog.set_level(logging.DEBUG)
    on_doctree_read(app, doctree)

    assert not any(record.levelno == logging.WARNING for record in caplog.records)
    assert any(
        "has no resolvable source path" in record.getMessage() and record.levelno == logging.DEBUG
        for record in caplog.records
    )
    assert getattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC) == {"index": 1}


def test_build_finished_logs_aggregate_unlinked_count(
    caplog: pytest.LogCaptureFixture,
) -> None:
    env = SimpleNamespace()
    setattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {"a": 2, "b": 1})
    app = SimpleNamespace(builder=SimpleNamespace(format="html"), env=env)

    caplog.set_level(logging.INFO)
    on_build_finished(app, None)

    assert "3 plantuml nodes are in no diagram link" in caplog.text


def test_env_purge_doc_removes_unlinked_count_for_purged_doc() -> None:
    env = SimpleNamespace()
    setattr(env, _ENV_PUML_DOCNAMES, {"pkg/a.puml": ("stale", None)})
    setattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {"stale": 2, "keep": 5})

    on_env_purge_doc(SimpleNamespace(), env, "stale")

    assert getattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC) == {"keep": 5}
    assert getattr(env, _ENV_PUML_DOCNAMES) == {}


def test_env_merge_info_merges_unlinked_counts_from_parallel_workers() -> None:
    env = SimpleNamespace()
    setattr(env, _ENV_PUML_DOCNAMES, {})
    setattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {"a": 1})

    other = SimpleNamespace()
    setattr(other, _ENV_PUML_DOCNAMES, {})
    setattr(other, _ENV_UNLINKED_NODE_COUNTS_BY_DOC, {"b": 4})

    on_env_merge_info(SimpleNamespace(), env, {"b"}, other)

    assert getattr(env, _ENV_UNLINKED_NODE_COUNTS_BY_DOC) == {"a": 1, "b": 4}


# ---------------------------------------------------------------------------
# URL building and escaping
# ---------------------------------------------------------------------------


class _FakeBuilder:
    def get_target_uri(self, docname: str) -> str:
        return f"{docname}.html"

    def get_relative_uri(self, from_docname: str, to_docname: str) -> str:
        _ = from_docname
        return f"{to_docname}.html"


@pytest.mark.parametrize(
    ("output_format", "expected"),
    [
        ("svg_obj", "../design/proxy.html"),
        ("svg", "design/proxy.html"),
    ],
)
def test_build_target_url_respects_output_mode(output_format: str, expected: str) -> None:
    url = _build_target_url(
        _FakeBuilder(),
        output_format,
        "_images",
        "index",
        "design/proxy",
        None,
    )

    assert url == expected


def test_build_target_url_appends_anchor() -> None:
    url = _build_target_url(
        _FakeBuilder(),
        "svg",
        "_images",
        "index",
        "design/proxy",
        "section-1",
    )

    assert url == "design/proxy.html#section-1"


@pytest.mark.parametrize(
    ("raw", "expected_fragment_count", "must_contain", "must_not_contain"),
    [
        ("design/proxy.html#my-section", 1, ["#my-section"], []),
        ("a#b#c", 1, ["%23"], []),
        ("design/has]]end.html", 0, ["%5D"], ["]]"]),
        ("path/a b[c].html", 0, [], [" ", "[", "]"]),
    ],
)
def test_escape_plantuml_url_core_safety(
    raw: str,
    expected_fragment_count: int,
    must_contain: list[str],
    must_not_contain: list[str],
) -> None:
    escaped = _escape_plantuml_url(raw)

    assert escaped.count("#") == expected_fragment_count
    for token in must_contain:
        assert token in escaped
    for token in must_not_contain:
        assert token not in escaped


def test_inject_links_inserts_directive_before_enduml() -> None:
    uml = "@startuml\n[A] --> [B]\n@enduml\n"

    result = _inject_links_into_uml(uml, {"A": "a.html"})

    assert "url of A is [[a.html]]" in result
    assert result.index("url of A") < result.index("@enduml")


def test_inject_links_quotes_alias_with_special_characters() -> None:
    uml = "@startuml\n@enduml\n"

    result = _inject_links_into_uml(uml, {"bad alias!": "x.html", "a::b::E": "e.html"})

    assert 'url of "bad alias!" is [[x.html]]' in result
    assert 'url of "a::b::E" is [[e.html]]' in result


def test_inject_links_warns_and_skips_alias_that_cannot_be_quoted(
    caplog: pytest.LogCaptureFixture,
) -> None:
    uml = "@startuml\n@enduml\n"

    caplog.set_level(logging.WARNING)
    result = _inject_links_into_uml(uml, {'say "hi"': "x.html", "two\nlines": "y.html"})

    assert "url of" not in result
    assert "cannot be written in a url directive" in caplog.text


def test_inject_links_appends_directives_when_enduml_missing() -> None:
    uml = "@startuml\n[A] --> [B]\n"

    result = _inject_links_into_uml(uml, {"A": "a.html"})

    assert result.endswith("url of A is [[a.html]]")


# ---------------------------------------------------------------------------
# refined call links
# ---------------------------------------------------------------------------

# ---------------------------------------------------------------------------
# call label linking
# ---------------------------------------------------------------------------


def test_link_message_label_wraps_the_label() -> None:
    uml = "@startuml\nA -> B : Get()\n@enduml"

    linked = _link_message_label(uml, 2, "Get", "d.html", None)

    assert linked == "@startuml\nA -> B : [[d.html Get()]]\n@enduml"


def test_link_message_label_adds_tooltip() -> None:
    linked = _link_message_label("A -> B : Get()", 1, "Get", "d.html", "Refined by: a, b")

    assert linked == "A -> B : [[d.html{Refined by: a, b} Get()]]"


_CALL_LABELS = [
    ("Get", "Get"),
    ("Get", "Get(x)"),
    ("Get", "Get (x)"),
    ("Get", "Box<T>::Get(x)"),
    ("Get", "Get<T>(x)"),
    ("Get", "Box<T>::Get<U>(x)"),
    ("Get", "ns::Box<ns::Pair<T, ns::Vector<U>>>::Get<ns::Vector<V>>(x)"),
    ("Get", 'Box<">">::Get(x)'),
    ("Get", "Box<'>'>::Get(x)"),
    ("Get", r'Box<"\">">::Get(x)'),
    ("Get", r"Box<'\'>'>::Get(x)"),
    ("Get", r'Box<"\\">::Get(x)'),
    ("Get", 'Box<"<({[>}">::Get(x)'),
    ("Get", "Box<(1 > 0)>::Get(x)"),
    ("Get", "Box<values[1 > 0]>::Get(x)"),
    ("Get", "Box<Value{(values[1] < 2)}>::Get(x)"),
    ("Get", 'Box<Pair<T, U>, (1 > 0)>::Get<">">(x)'),
    ("Get", "::Get(x)"),
    ("Get", "::ns::Box<T>::Get<U>(x)"),
    ("Get", "Box<T> :: Get<U> (x)"),
    ("Get", "Box<T>::Get<U>"),
    ("operator()", "operator()(x)"),
    ("operator()", "Box<T>::operator()(x)"),
    ("operator bool", "operator bool()"),
    ("operator ns::Type", "Box<T>::operator ns::Type()"),
    ("operator ns::Vector<T>", "operator ns::Vector<T>()"),
    ("operator<", "operator<(x)"),
]


@pytest.mark.parametrize(("method", "label"), _CALL_LABELS)
def test_names_method_accepts_call_labels(method: str, label: str) -> None:
    assert names_method(label, method)


@pytest.mark.parametrize(("method", "label"), _CALL_LABELS)
def test_link_message_label_preserves_complete_call_label(method: str, label: str) -> None:
    assert _link_message_label(f"A -> B : {label}", 1, method, "d.html", None) == f"A -> B : [[d.html {label}]]"


@pytest.mark.parametrize(
    "label",
    [
        "Other(x)",
        "GetOther(x)",
        "Box<T>::GetOther<U>(x)",
        "Get::Other(x)",
        "Get<T>::Other(x)",
        "Box<Get>::Other(x)",
        "Other(Get(x))",
        "Other(ns::Get<T>(x))",
        "Box<T>::Other(Get(x))",
        "Box<T>::Other<ns::Get>(x)",
        "Get<T>Other(x)",
        "Box<T>::Get<U>Other(x)",
        "Box<T::Get(x)",
        "Get<T(x)",
        "Box<T>>::Get(x)",
        'Box<"unclosed>::Get(x)',
        "Box<'unclosed>::Get(x)",
        r'Box<"escaped\">::Get(x)',
        "Box<(1 > 0>::Get(x)",
        "Box<values[1 > 0>::Get(x)",
        "Box<Value{1 > 0>::Get(x)",
        "Box<(1]>::Get(x)",
        "Box<[1}>::Get(x)",
        "Box<{1)}>::Get(x)",
        "Box<T)>::Get(x)",
        "Get<(1]>(x)",
        "Other(x)::Get(x)",
    ],
)
def test_names_method_rejects_stale_call_labels(label: str) -> None:
    assert not names_method(label, "Get")
    assert _link_message_label(f"A -> B : {label}", 1, "Get", "d.html", None) == f"A -> B : {label}"


def test_link_ref_text_wraps_text_after_the_colon() -> None:
    assert link_ref_text("ref over A, B : arch-ref setter", 1, "d.html") == "ref over A, B : [[d.html arch-ref setter]]"
    assert link_ref_text('ref over "a:b" : arch-ref x', 1, "d.html") == 'ref over "a:b" : [[d.html arch-ref x]]'


def test_link_ref_text_wraps_text_of_multiline_ref() -> None:
    uml = "A -> B : Get()\nref over A, B\n\n  arch-ref setter\nend ref"

    assert link_ref_text(uml, 2, "d.html") == "A -> B : Get()\nref over A, B\n\n  [[d.html arch-ref setter]]\nend ref"


@pytest.mark.parametrize(
    ("uml", "line"),
    [
        ("ref over A : arch-refs x", 1),
        ("ref over A : other", 1),
        ("ref over A : [[x arch-ref a]]", 1),
        ("A -> B : arch-ref x", 1),
        ("ref over A, B\n  see arch-ref x\nend ref", 1),
        ("ref over A, B\n  [[x arch-ref a]]\nend ref", 1),
        ("ref over A, B\n  arch-ref x\nend ref", 2),
        ("ref over A, B", 1),
        ("ref over A : arch-ref x", 2),
    ],
)
def test_link_ref_text_leaves_other_lines_unchanged(uml: str, line: int) -> None:
    assert link_ref_text(uml, line, "d.html") == uml


def test_link_refs_skips_targets_outside_the_documents() -> None:
    uml = "ref over A : arch-ref a\nref over A : arch-ref b"

    linked = _link_refs(uml, [(1, "pkg/a.puml"), (2, "pkg/b.puml")], lambda t: "a.html" if t == "pkg/a.puml" else None)

    assert linked == "ref over A : [[a.html arch-ref a]]\nref over A : arch-ref b"


def test_hide_window_end_markers_removes_only_the_marker_lines() -> None:
    uml = "A ->> B : Get()\n  ref over B : score-window-end\nREF OVER B :score-window-end  \nref over B : arch-ref x\nB -> C : Get()"

    assert _hide_window_end_markers(uml) == "A ->> B : Get()\nref over B : arch-ref x\nB -> C : Get()"


def test_link_page_anchors_points_anchor_links_at_the_page() -> None:
    uml = 'url of A is [[#fm-a{tip}]]\nurl of B is [[#cause]]\nurl of C is [[other.html#x]]\nnote "[[#]]" as N'

    assert _link_page_anchors(uml, "../page/index.html") == (
        "url of A is [[../page/index.html#fm-a{tip}]]\n"
        "url of B is [[../page/index.html#cause]]\n"
        "url of C is [[other.html#x]]\n"
        'note "[[#]]" as N'
    )


def test_link_page_anchors_keeps_anchors_of_an_inline_page() -> None:
    assert _link_page_anchors("url of A is [[#x]]", "") == "url of A is [[#x]]"


def test_link_message_label_uses_the_colon_outside_quotes() -> None:
    linked = _link_message_label('"a:b" -> B : Get()', 1, "Get", "d.html", None)

    assert linked == '"a:b" -> B : [[d.html Get()]]'


@pytest.mark.parametrize(
    ("uml", "line"),
    [
        ("A -> B : Other()", 1),
        ("A -> B : [[x Get()]]", 1),
        ("A -> B : [[x Box<T>::Get<U>(x)]]", 1),
        ("A -> B : Box<T>::Get<U>(x) ]]", 1),
        ("A -> B", 1),
        ("A -> B : Get()", 2),
        ("A -> B : GetAll()", 1),
    ],
)
def test_link_message_label_leaves_other_lines_unchanged(uml: str, line: int) -> None:
    assert _link_message_label(uml, line, "Get", "d.html", None) == uml


# ---------------------------------------------------------------------------
# link injection in doctree-resolved
# ---------------------------------------------------------------------------


def _resolve_uml(
    monkeypatch: pytest.MonkeyPatch,
    uml: str,
    element_links: dict[str, dict[str, str]],
    call_links: dict[str, list[tuple[int, str, list[str]]]],
    docnames: dict[str, tuple[str, str | None]],
    ref_links: dict[str, list[tuple[int, str]]] | None = None,
) -> str:
    """Run ``on_doctree_resolved`` for ``pkg/overview.puml`` and return the injected UML."""

    class _FakePlantumlNode(nodes.Element):
        pass

    monkeypatch.setattr(clickable_plantuml_module, "_get_plantuml_node_class", lambda: _FakePlantumlNode)

    node = _FakePlantumlNode()
    node["filename"] = "overview.puml"
    node["incdir"] = "pkg"
    node["uml"] = uml
    doctree = nodes.document("", "")
    doctree += node

    env = SimpleNamespace()
    setattr(env, _ENV_ELEMENT_LINKS, element_links)
    setattr(env, _ENV_CALL_LINKS, call_links)
    setattr(env, _ENV_REF_LINKS, ref_links or {})
    setattr(env, _ENV_SOURCE_KEYS, _source_keys(element_links, call_links, ref_links or {}) | {"pkg/overview.puml"})
    setattr(env, _ENV_WORKSPACE_OFFSET, "/workspace")
    setattr(env, _ENV_PUML_DOCNAMES, docnames)

    class _ResolveBuilder:
        format = "html"
        imagedir = "_images"

        def get_relative_uri(self, from_docname: str, to_docname: str) -> str:
            _ = from_docname
            return f"{to_docname}.html"

    app = SimpleNamespace(
        builder=_ResolveBuilder(),
        config=SimpleNamespace(plantuml_output_format="svg"),
        srcdir="/workspace",
        env=env,
    )
    on_doctree_resolved(app, doctree, "index")
    return node["uml"]


def test_doctree_resolved_injects_element_link(monkeypatch: pytest.MonkeyPatch) -> None:
    uml = _resolve_uml(
        monkeypatch,
        "@startuml\n[Proxy]\n@enduml\n",
        {"pkg/overview.puml": {"Proxy": "pkg/proxy.puml"}},
        {},
        {"pkg/proxy.puml": ("design/proxy", "proxy-section")},
    )

    assert "url of Proxy is [[design/proxy.html#proxy-section]]" in uml


def test_doctree_resolved_skips_target_outside_the_documents(monkeypatch: pytest.MonkeyPatch) -> None:
    uml = _resolve_uml(
        monkeypatch,
        "@startuml\n[Proxy]\n@enduml\n",
        {"pkg/overview.puml": {"Proxy": "pkg/proxy.puml"}},
        {},
        {},
    )

    assert "url of" not in uml


_OVERVIEW_UML = "@startuml\n\nApp -> seooc : Get()\nseooc -> Ext : Log()\n@enduml"


def test_doctree_resolved_links_call_to_its_detail(monkeypatch: pytest.MonkeyPatch) -> None:
    uml = _resolve_uml(
        monkeypatch,
        _OVERVIEW_UML,
        {},
        {"pkg/overview.puml": [(3, "Get", ["pkg/component.puml"])]},
        {"pkg/component.puml": ("design/component", None)},
    )

    assert "App -> seooc : [[design/component.html Get()]]" in uml
    assert "seooc -> Ext : Log()" in uml


@pytest.mark.parametrize(("method", "label"), _CALL_LABELS)
def test_doctree_resolved_applies_diagram_links_to_complete_call_label(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, method: str, label: str
) -> None:
    _write_links(
        tmp_path,
        call_links=[{"source": "pkg/overview.puml", "line": 2, "method": method, "targets": ["pkg/component.puml"]}],
    )
    element_links, call_links, ref_links = _load_diagram_links(tmp_path)
    source = f"@startuml\nApp -> seooc : {label}\nseooc -> Ext : Log()\n@enduml"

    uml = _resolve_uml(
        monkeypatch,
        source,
        element_links,
        call_links,
        {"pkg/component.puml": ("design/component", None)},
        ref_links,
    )

    assert uml == f"@startuml\nApp -> seooc : [[design/component.html {label}]]\nseooc -> Ext : Log()\n@enduml"


def test_doctree_resolved_names_all_details_in_tooltip(monkeypatch: pytest.MonkeyPatch) -> None:
    uml = _resolve_uml(
        monkeypatch,
        _OVERVIEW_UML,
        {},
        {"pkg/overview.puml": [(3, "Get", ["pkg/a.puml", "pkg/b.puml"])]},
        {"pkg/a.puml": ("design/a", None), "pkg/b.puml": ("design/b", None)},
    )

    assert "App -> seooc : [[design/a.html{Refined by: a, b} Get()]]" in uml


def test_doctree_resolved_keeps_stale_call_line(monkeypatch: pytest.MonkeyPatch) -> None:
    uml = _resolve_uml(
        monkeypatch,
        _OVERVIEW_UML,
        {},
        {"pkg/overview.puml": [(4, "Get", ["pkg/component.puml"])]},
        {"pkg/component.puml": ("design/component", None)},
    )

    assert uml == _OVERVIEW_UML


def test_doctree_resolved_links_arch_ref_and_hides_window_end_marker(monkeypatch: pytest.MonkeyPatch) -> None:
    uml = _resolve_uml(
        monkeypatch,
        "@startuml\nref over A : score-window-end\nref over A, B : arch-ref setter\n@enduml",
        {},
        {},
        {"pkg/setter.puml": ("design/setter", None)},
        {"pkg/overview.puml": [(3, "pkg/setter.puml")]},
    )

    assert uml == "@startuml\nref over A, B : [[design/setter.html arch-ref setter]]\n@enduml"


def test_doctree_resolved_links_page_anchor_without_diagram_links(monkeypatch: pytest.MonkeyPatch) -> None:
    uml = _resolve_uml(monkeypatch, "@startuml\nurl of A is [[#cause]]\n@enduml", {}, {}, {})

    assert uml == "@startuml\nurl of A is [[index.html#cause]]\n@enduml"
