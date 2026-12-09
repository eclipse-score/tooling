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
"""L0 tests of lobster_sphinx_needs."""

import json
import os
import tempfile
import unittest

from lobster.common.errors import Message_Handler
from lobster.common.io import lobster_read
from lobster.common.location import File_Reference
from lobster_sphinx_needs import (
    ConfigError,
    convert,
    convert_need,
    load_config,
    main,
    parse_link,
    render_rst,
    select_rule,
)

CONFIG = """\
conversion-rules:
  - need-type: stkh_req
    kind: AssumedSystemReq
    status-field: status
    exclude-status: [invalid]
  - need-type: comp_req
    kind: CompReq
    version-field: version
    status-field: status
    exclude-status: [invalid]
    tags:
      - derived_from
      - covers
"""

NEEDS = {
    "comp_req__bits__set": {
        "id": "comp_req__bits__set",
        "type": "comp_req",
        "title": "Set bits",
        "content": "The component shall set *bits*.",
        "version": 2,
        "status": "valid",
        "safety": "ASIL_B",
        "docname": "requirements/index",
        "lineno": 33,
        "satisfied_by": ["comp__bits[version==1]"],
        "derived_from": ["feat_req__bits[version==3]"],
        "covers": ["aou_req__bits__ints"],
    },
    "comp_req__bits__old": {
        "id": "comp_req__bits__old",
        "type": "comp_req",
        "title": "Old",
        "content": "",
        "version": 1,
        "status": "invalid",
    },
    "aou_req__bits__ints": {"id": "aou_req__bits__ints", "type": "aou_req", "title": "Ints", "version": 1},
    "stkh_req__fast": {"id": "stkh_req__fast", "type": "stkh_req", "title": "Fast", "status": "valid"},
    "stkh_req__small": {"id": "stkh_req__small", "type": "stkh_req", "title": "Small", "status": "valid"},
    "stkh_req__old": {"id": "stkh_req__old", "type": "stkh_req", "title": "Old", "status": "invalid"},
}


def _write(directory, name, content):
    path = os.path.join(directory, name)
    with open(path, "w", encoding="utf-8") as f:
        f.write(content if isinstance(content, str) else json.dumps(content))
    return path


def _needs_json(needs, version="1.0"):
    return {"current_version": version, "versions": {version: {"needs": needs}}}


class ParseLinkTest(unittest.TestCase):
    def test_plain_id(self):
        self.assertEqual(str(parse_link("feat_req__x", "req")), "req feat_req__x")

    def test_version_filter_becomes_tag_version(self):
        self.assertEqual(str(parse_link("feat_req__x[version==2]", "req")), "req feat_req__x@2")

    def test_quoted_version_filter(self):
        self.assertEqual(str(parse_link("feat_req__x[version=='2']", "req")), "req feat_req__x@2")
        self.assertEqual(str(parse_link('feat_req__x[version == "2"]', "req")), "req feat_req__x@2")

    def test_other_filters_are_an_error(self):
        for value in ("feat_req__x[status=='valid']", "feat_req__x[version==1.0]", "feat_req__x[]"):
            with self.subTest(value=value), self.assertRaisesRegex(ConfigError, "unsupported link filter"):
                parse_link(value, "req")


class ConvertTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.rule = select_rule(load_config(_write(self.tmp.name, "config.yaml", CONFIG)), "comp_req")

    def test_converts_matching_needs_like_lobster_trlc(self):
        needs = _write(self.tmp.name, "needs.json", _needs_json(NEEDS))
        converted = convert([needs], self.rule)

        self.assertEqual([item.name for _, item in converted], ["comp_req__bits__set"])
        data = converted[0][1].to_json()
        self.assertEqual(data["tag"], "req comp_req__bits__set@2")
        self.assertEqual(data["framework"], "Sphinx-Needs")
        self.assertEqual(data["kind"], "CompReq")
        self.assertEqual(data["text"], "The component shall set *bits*.")
        self.assertEqual(data["status"], "valid")
        self.assertEqual(data["refs"], ["req feat_req__bits@3", "req aou_req__bits__ints"])
        self.assertEqual(data["location"]["file"], "docs/requirements/index.rst")
        self.assertEqual(data["location"]["line"], 33)

    def test_reads_needs_json_from_tree_artifact_directory(self):
        tree = os.path.join(self.tmp.name, "needs_tree")
        os.mkdir(tree)
        _write(tree, "needs.json", _needs_json(NEEDS))

        converted = convert([tree], self.rule)

        self.assertEqual([item.name for _, item in converted], ["comp_req__bits__set"])

    def test_source_root_prefixes_need_location(self):
        needs = _write(self.tmp.name, "needs.json", _needs_json(NEEDS))

        converted = convert([needs], self.rule, source_root="specifications")

        location = converted[0][1].location
        assert isinstance(location, File_Reference)
        self.assertEqual(location.filename, "specifications/requirements/index.rst")

    def test_description_falls_back_to_title(self):
        need = dict(NEEDS["comp_req__bits__set"], content="")
        needs = _write(self.tmp.name, "needs.json", _needs_json({need["id"]: need}))
        self.assertEqual(convert([needs], self.rule)[0][1].text, "Set bits")

    def test_single_version_is_used_without_current_version(self):
        data = {"versions": {"": {"needs": NEEDS}}}
        needs = _write(self.tmp.name, "needs.json", data)
        self.assertEqual(len(convert([needs], self.rule)), 1)

    def test_external_needs_are_skipped(self):
        external = {"comp_req__other__x": {**NEEDS["comp_req__bits__set"], "is_external": True}}
        needs = _write(self.tmp.name, "needs.json", _needs_json({**NEEDS, **external}))
        self.assertEqual([item.name for _, item in convert([needs], self.rule)], ["comp_req__bits__set"])

    def test_duplicate_need_in_two_files_is_an_error(self):
        first = _write(self.tmp.name, "a.json", _needs_json(NEEDS))
        second = _write(self.tmp.name, "b.json", _needs_json(NEEDS))
        with self.assertRaises(ConfigError):
            convert([first, second], self.rule)

    def test_unknown_rule_key_is_an_error(self):
        path = _write(self.tmp.name, "bad.yaml", CONFIG + "    record-type: CompReq\n")
        with self.assertRaises(ConfigError):
            load_config(path)

    def test_need_type_selects_the_rule(self):
        needs = _write(self.tmp.name, "needs.json", _needs_json(NEEDS))
        rule = select_rule(load_config(_write(self.tmp.name, "c.yaml", CONFIG)), "stkh_req")
        self.assertEqual([item.kind for _, item in convert([needs], rule)], ["AssumedSystemReq"] * 2)

    def test_no_selected_need_is_an_error(self):
        needs = _write(self.tmp.name, "needs.json", _needs_json(NEEDS))
        with self.assertRaisesRegex(ConfigError, "satisfied by comp__missing"):
            convert([needs], self.rule, "comp__missing")

    def test_unknown_need_type_is_an_error(self):
        with self.assertRaises(ConfigError):
            select_rule(load_config(_write(self.tmp.name, "c.yaml", CONFIG)), "feat_req")

    def test_satisfied_by_selects_needs_of_one_component(self):
        needs = dict(NEEDS)
        needs["comp_req__other__get"] = dict(
            NEEDS["comp_req__bits__set"], id="comp_req__other__get", satisfied_by=["comp__other"]
        )
        needs["comp_req__bits__unlinked"] = dict(NEEDS["comp_req__bits__set"], id="comp_req__bits__unlinked")
        del needs["comp_req__bits__unlinked"]["satisfied_by"]
        path = _write(self.tmp.name, "needs.json", _needs_json(needs))
        self.assertEqual(
            [item.name for _, item in convert([path], self.rule, "comp__bits")],
            ["comp_req__bits__set"],
        )
        self.assertEqual(
            [item.name for _, item in convert([path], self.rule, "comp__other")],
            ["comp_req__other__get"],
        )


class MainTest(unittest.TestCase):
    def test_writes_lobster_file_and_rst_page(self):
        with tempfile.TemporaryDirectory() as tmp:
            config = _write(tmp, "config.yaml", CONFIG)
            needs = _write(tmp, "needs.json", _needs_json(NEEDS))
            out = os.path.join(tmp, "out.lobster")
            rst = os.path.join(tmp, "out.rst")

            self.assertEqual(
                main(
                    [
                        needs,
                        "--config",
                        config,
                        "--need-type",
                        "comp_req",
                        "--satisfied-by",
                        "comp__bits",
                        "--out",
                        out,
                        "--rst-out",
                        rst,
                        "--title",
                        "Component Requirements",
                    ]
                ),
                0,
            )

            items = {}
            lobster_read(Message_Handler(), out, "level", items)
            self.assertEqual(list(items), ["req comp_req__bits__set"])
            with open(rst, encoding="utf-8") as f:
                page = f.read()
            self.assertTrue(page.startswith("Component Requirements\n======================\n"))
            self.assertIn(
                "   * - ``comp_req__bits__set``\n     - Set bits\n     - The component shall set *bits*.", page
            )
            self.assertIn("     - ``2``\n     - ``ASIL_B``\n", page)

    def test_rst_keeps_content_structure(self):
        need = dict(NEEDS["comp_req__bits__set"], content="Shall:\n\n- one\n- two", safety="")
        rule = select_rule(load_config(_write(self._tmp(), "c.yaml", CONFIG)), "comp_req")
        converted = [(need, convert_need(need, rule, "needs.json"))]
        self.assertIn("     - Shall:\n\n       - one\n       - two\n     - ``2``\n     -\n", render_rst("T", converted))

    def _tmp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        return tmp.name

    def test_no_selected_need_returns_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            config = _write(tmp, "config.yaml", CONFIG)
            needs = _write(tmp, "needs.json", _needs_json(NEEDS))
            out = os.path.join(tmp, "out.lobster")
            argv = [needs, "--config", config, "--need-type", "stkh_req", "--out", out]
            self.assertEqual(main(argv), 0)
            self.assertEqual(main([*argv, "--satisfied-by", "comp__missing"]), 1)

    def test_invalid_config_returns_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            config = _write(tmp, "config.yaml", "conversion-rules:\n  - kind: CompReq\n")
            needs = _write(tmp, "needs.json", _needs_json(NEEDS))
            self.assertEqual(
                main([needs, "--config", config, "--need-type", "comp_req", "--out", os.path.join(tmp, "out.lobster")]),
                1,
            )


if __name__ == "__main__":
    unittest.main()
