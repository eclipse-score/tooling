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
"""Tests for sphinx_html_merge."""

import filecmp
import json
import os
import shutil
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

from sphinx_html_merge import PAGEFIND_WINDOW, build_search_index, merge_html_dirs


def _write(path: Path, content: str = "") -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


class TestMergeHtmlDirs(unittest.TestCase):
    """Tests for merge_html_dirs / copy_html_files."""

    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        self.output = self.root / "output"

    def test_nested_dep_page_rewrites_sibling_link_with_full_depth(self) -> None:
        """Regression test: a dependency's link to a sibling module from a
        page nested two directories deep must climb back out to the merged
        site root before descending into the sibling, not just one level.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(
            dep_a / "sub" / "deep" / "page.html",
            '<a href="dep_b/index.html">link</a>',
        )

        dep_b = self.root / "dep_b"
        _write(dep_b / "index.html", "<html></html>")

        merge_html_dirs(
            self.output,
            main,
            [("dep_a", dep_a), ("dep_b", dep_b)],
        )

        content = (self.output / "dep_a" / "sub" / "deep" / "page.html").read_text()
        self.assertIn('href="../../../dep_b/index.html"', content)

    def test_static_and_module_rewrites_agree_on_depth(self) -> None:
        """The _static rewrite and the sibling-module rewrite must use the
        same depth computation; a page linking to both should get the same
        number of '../' for each.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(
            dep_a / "sub" / "page.html",
            '<link href="_static/theme.css"><a href="dep_b/index.html">link</a>',
        )

        dep_b = self.root / "dep_b"
        _write(dep_b / "index.html", "<html></html>")

        merge_html_dirs(
            self.output,
            main,
            [("dep_a", dep_a), ("dep_b", dep_b)],
        )

        content = (self.output / "dep_a" / "sub" / "page.html").read_text()
        self.assertIn('href="../../_static/theme.css"', content)
        self.assertIn('href="../../dep_b/index.html"', content)

    def test_single_dependency_still_drops_own_static(self) -> None:
        """Regression test: with exactly one dependency there are no sibling
        modules to rewrite links for, but the dependency's own _static/ must
        still be dropped in favor of the merged site's shared _static/ — this
        must not depend on whether the sibling set happens to be non-empty.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")
        _write(main / "_static" / "theme.css", "/* main theme */")

        dep_a = self.root / "dep_a"
        _write(dep_a / "index.html", "<html></html>")
        _write(dep_a / "_static" / "theme.css", "/* dep theme, must be dropped */")

        merge_html_dirs(self.output, main, [("dep_a", dep_a)])

        self.assertFalse((self.output / "dep_a" / "_static").exists())
        self.assertTrue((self.output / "_static" / "theme.css").exists())

    def test_doctrees_are_never_published(self) -> None:
        """Regression test: Sphinx's build cache (.doctrees) must never be
        copied into the merged, published site — for the main module or for
        any dependency.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")
        _write(main / ".doctrees" / "index.doctree", "pickled-state")

        dep_a = self.root / "dep_a"
        _write(dep_a / "index.html", "<html></html>")
        _write(dep_a / ".doctrees" / "index.doctree", "pickled-state")

        merge_html_dirs(self.output, main, [("dep_a", dep_a)])

        self.assertFalse((self.output / ".doctrees").exists())
        self.assertFalse((self.output / "dep_a" / ".doctrees").exists())

    def test_sources_dir_is_still_published(self) -> None:
        """_sources/ backs Sphinx's "view page source" links and is real HTML
        output, unlike .doctrees — it must survive the merge.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")
        _write(main / "_sources" / "index.rst.txt", "Index\n=====\n")

        merge_html_dirs(self.output, main, [])

        self.assertTrue((self.output / "_sources" / "index.rst.txt").exists())

    def test_extra_static_copied_after_main(self) -> None:
        """extra_static entries must land under output/_static/ and are
        copied after the main module, so they can override theme defaults.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")
        _write(main / "_static" / "logo.svg", "main-logo")

        extra = self.root / "custom_logo.svg"
        _write(extra, "custom-logo")

        merge_html_dirs(
            self.output,
            main,
            [],
            extra_static=[(str(extra), "logo.svg")],
        )

        self.assertEqual((self.output / "_static" / "logo.svg").read_text(), "custom-logo")

    def test_deps_are_always_a_flat_transitive_set_no_nested_skip_needed(self) -> None:
        """sphinx_module.bzl always passes --dep as the transitive closure
        (SphinxModuleInfo.transitive_modules), each pointing at that module's
        own_html_dir — a module's own, unmerged Sphinx output, never another
        module's already-merged tree. There is therefore nothing nested to
        skip: this merge script has no special-casing for a dep's
        subdirectory happening to share a name with another dep, and copies
        it verbatim. Guards against reintroducing the old nested-sibling-skip
        heuristic, which existed only because deps used to be each other's
        *merged* trees (recursively containing further-nested deps) before
        the merge was flattened.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(dep_a / "index.html", "<html></html>")
        # Coincidentally named the same as another --dep entry below. Under
        # the old nested-merge design this could only happen via actual
        # nesting and had to be skipped; under the flat design it's just a
        # same-named subdirectory in dep_a's own tree, copied like any other.
        _write(dep_a / "dep_b" / "page.html", "<html>dep_a's own dep_b/ subdirectory</html>")

        dep_b = self.root / "dep_b"
        _write(dep_b / "index.html", "<html>canonical dep_b</html>")

        merge_html_dirs(
            self.output,
            main,
            [("dep_a", dep_a), ("dep_b", dep_b)],
        )

        self.assertEqual(
            (self.output / "dep_a" / "dep_b" / "page.html").read_text(),
            "<html>dep_a's own dep_b/ subdirectory</html>",
        )
        self.assertEqual(
            (self.output / "dep_b" / "index.html").read_text(),
            "<html>canonical dep_b</html>",
        )

    def test_main_page_links_to_dependency_are_not_rewritten(self) -> None:
        """Documents a current limitation: only dependency HTML
        (is_dependency=True) gets its links rewritten. A main-module page
        that links directly to a dependency keeps an unqualified href
        regardless of how deep the main page is nested, so such links must
        already be authored relative to the merged site root (e.g. via
        sphinx-needs external_needs base_url) rather than as a plain relative
        path - the merge step will not fix them up.
        """
        main = self.root / "main"
        _write(
            main / "guide" / "page.html",
            '<a href="dep_a/index.html">link</a>',
        )

        dep_a = self.root / "dep_a"
        _write(dep_a / "index.html", "<html></html>")

        merge_html_dirs(self.output, main, [("dep_a", dep_a)])

        content = (self.output / "guide" / "page.html").read_text()
        self.assertIn('href="dep_a/index.html">link', content)

    def test_multi_segment_dep_path_counts_every_segment_for_depth(self) -> None:
        """A dependency placed at <repo>/<package>/<name> sits three levels
        below the site root, so its _static and sibling-module links must
        climb three levels plus the page's own depth. Only hrefs that start
        with the sibling's full path (authored relative to the site root) are
        rewritten.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(
            dep_a / "sub" / "page.html",
            '<link href="_static/theme.css"><a href="_main/pkg/dep_b/index.html">link</a>',
        )

        dep_b = self.root / "dep_b"
        _write(dep_b / "index.html", "<html></html>")

        merge_html_dirs(
            self.output,
            main,
            [("_main/pkg/dep_a", dep_a), ("_main/pkg/dep_b", dep_b)],
        )

        content = (self.output / "_main" / "pkg" / "dep_a" / "sub" / "page.html").read_text()
        self.assertIn('href="../../../../_static/theme.css"', content)
        self.assertIn('href="../../../../_main/pkg/dep_b/index.html"', content)
        self.assertTrue((self.output / "_main" / "pkg" / "dep_b" / "index.html").exists())

    def test_same_name_deps_with_different_paths_stay_apart(self) -> None:
        """Two dependencies sharing a final name but differing in path must
        each keep their own content.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(dep_a / "index.html", "<html>from pkg_a</html>")

        dep_b = self.root / "dep_b"
        _write(dep_b / "index.html", "<html>from pkg_b</html>")

        merge_html_dirs(
            self.output,
            main,
            [("_main/pkg_a/dup", dep_a), ("_main/pkg_b/dup", dep_b)],
        )

        self.assertEqual(
            (self.output / "_main" / "pkg_a" / "dup" / "index.html").read_text(),
            "<html>from pkg_a</html>",
        )
        self.assertEqual(
            (self.output / "_main" / "pkg_b" / "dup" / "index.html").read_text(),
            "<html>from pkg_b</html>",
        )

    def test_literal_href_text_in_code_block_is_not_rewritten(self) -> None:
        """Regression test: a <pre>/<code> block showing example markup that
        happens to contain the literal text `href="dep_b/..."` (e.g. a code
        sample explaining how to write a link) must not be mistaken for a
        real navigational attribute and rewritten - only genuine anchors
        outside the protected block are link-rewriting targets.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(
            dep_a / "sub" / "page.html",
            '<pre>&lt;a href="dep_b/index.html"&gt;example&lt;/a&gt;</pre><a href="dep_b/index.html">real link</a>',
        )

        dep_b = self.root / "dep_b"
        _write(dep_b / "index.html", "<html></html>")

        merge_html_dirs(
            self.output,
            main,
            [("dep_a", dep_a), ("dep_b", dep_b)],
        )

        content = (self.output / "dep_a" / "sub" / "page.html").read_text()
        # The real anchor outside <pre> is rewritten for the new nesting depth.
        self.assertIn('<a href="../../dep_b/index.html">real link</a>', content)
        # The escaped example text inside <pre> is left exactly as authored.
        self.assertIn(
            '<pre>&lt;a href="dep_b/index.html"&gt;example&lt;/a&gt;</pre>',
            content,
        )

    def test_href_text_in_script_block_is_not_rewritten(self) -> None:
        """Regression test: a JS string literal inside <script> that contains
        `href="..."` (e.g. code building a link programmatically) must not be
        rewritten by the HTML link-fixing regexes - <script> bodies are
        opaque to them.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(
            dep_a / "sub" / "page.html",
            '<script>var link = \'<a href="dep_b/x.html">\';</script><a href="dep_b/index.html">real link</a>',
        )

        dep_b = self.root / "dep_b"
        _write(dep_b / "index.html", "<html></html>")

        merge_html_dirs(
            self.output,
            main,
            [("dep_a", dep_a), ("dep_b", dep_b)],
        )

        content = (self.output / "dep_a" / "sub" / "page.html").read_text()
        self.assertIn('<a href="../../dep_b/index.html">real link</a>', content)
        self.assertIn("var link = '<a href=\"dep_b/x.html\">';", content)

    def test_script_src_attribute_is_still_rewritten(self) -> None:
        """Regression test: a real `<script src="_static/...">` tag - e.g.
        Sphinx's own documentation_options.js / theme.js includes - has its
        src attribute in the OPENING TAG, not the body. Protecting the whole
        <script>...</script> element (including the opening tag) would hide
        this attribute from the rewriting regexes and silently break every
        JS asset link on dependency pages. Only the body must be protected.
        """
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        _write(
            dep_a / "sub" / "page.html",
            '<script src="../_static/documentation_options.js"></script>'
            "<script>var link = '<a href=\"dep_b/x.html\">';</script>",
        )

        merge_html_dirs(self.output, main, [("dep_a", dep_a)])

        content = (self.output / "dep_a" / "sub" / "page.html").read_text()
        # The real src attribute on the opening tag is rewritten for the new depth.
        self.assertIn('<script src="../../_static/documentation_options.js"></script>', content)
        # The unrelated script body's example text is still left untouched.
        self.assertIn("var link = '<a href=\"dep_b/x.html\">';", content)

    def test_protected_body_with_placeholder_text_is_restored_verbatim(self) -> None:
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        page = "<pre>first \x00PROTECTED_BLOCK_1\x00</pre><code>second</code>"
        _write(dep_a / "page.html", page)

        merge_html_dirs(self.output, main, [("dep_a", dep_a)])

        self.assertEqual((self.output / "dep_a" / "page.html").read_text(), page)

    def test_placeholder_text_with_unknown_index_is_kept(self) -> None:
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        page = "<p>\x00PROTECTED_BLOCK_7\x00</p><code>only block</code>"
        _write(dep_a / "page.html", page)

        merge_html_dirs(self.output, main, [("dep_a", dep_a)])

        self.assertEqual((self.output / "dep_a" / "page.html").read_text(), page)

    def test_undecodable_dependency_page_is_copied_unchanged(self) -> None:
        """A dependency page that is not UTF-8 is copied as-is instead of aborting the merge."""
        main = self.root / "main"
        _write(main / "index.html", "<html></html>")

        dep_a = self.root / "dep_a"
        raw = b'<a href="_static/x.css">\xff</a>'
        (dep_a / "sub").mkdir(parents=True)
        (dep_a / "sub" / "page.html").write_bytes(raw)

        with self.assertLogs(level="WARNING") as logs:
            merge_html_dirs(self.output, main, [("dep_a", dep_a)])

        self.assertEqual((self.output / "dep_a" / "sub" / "page.html").read_bytes(), raw)
        self.assertIn("Failed to process", logs.output[0])


class TestBuildSearchIndex(unittest.TestCase):
    """Tests for build_search_index."""

    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        self.output = self.root / "output"

    def _merge(self, search_script: bool = True) -> None:
        main = self.root / "main"
        page = '<html lang="en"><body><nav>menu</nav><div data-pagefind-body><h1>{}</h1></div></body></html>'
        _write(main / "index.html", page.format("Main"))
        if search_script:
            _write(main / "_static" / "js" / "score_search.js")
        dep = self.root / "dep"
        _write(dep / "sub" / "page.html", page.format("Dependency"))
        _write(dep / "empty.html", "<html><body></body></html>")
        merge_html_dirs(self.output, main, [("dep", dep)])

    def test_indexes_main_and_dependency_pages(self) -> None:
        self._merge()

        build_search_index(self.output)

        entry = json.loads((self.output / "_pagefind" / "pagefind-entry.json").read_text())
        self.assertEqual(entry["languages"]["en"]["page_count"], 2)
        self.assertTrue((self.output / "_pagefind" / "pagefind-component-ui.js").is_file())

    def test_skips_sites_without_search_script(self) -> None:
        self._merge(search_script=False)

        build_search_index(self.output, pagefind="/nonexistent")

        self.assertFalse((self.output / "_pagefind").exists())

    def test_index_does_not_depend_on_file_creation_order(self) -> None:
        names = [f"page_{i}.html" for i in range(20)]
        page = '<html lang="en"><body><div data-pagefind-body><h1>Page {}</h1></div></body></html>'
        sites = []
        for order in (names, names[::-1]):
            site = self.root / f"site_{len(sites)}"
            _write(site / "_static" / "js" / "score_search.js")
            for name in order:
                _write(site / name, page.format(name))
            build_search_index(site)
            sites.append(site / "_pagefind")

        comparison = filecmp.dircmp(*sites)
        self.assertEqual(comparison.left_only + comparison.right_only + comparison.diff_files, [])
        self.assertEqual(sorted(comparison.common_dirs), ["fragment", "index"])

    def test_fails_when_pagefind_fails(self) -> None:
        self._merge()

        with self.assertRaises(RuntimeError):
            build_search_index(self.output, pagefind="false")

    def test_fails_when_pagefind_hangs(self) -> None:
        self._merge()
        hang = self.root / "hang"
        _write(hang, "#!/bin/sh\nexec sleep 60\n")
        os.chmod(hang, 0o755)

        with self.assertRaisesRegex(RuntimeError, "did not answer"):
            build_search_index(self.output, pagefind=hang, timeout=0.5)

    def test_indexes_many_large_pages(self) -> None:
        page = '<html lang="en"><body><div data-pagefind-body><h1>Page {}</h1><p>{}</p></div></body></html>'
        _write(self.output / "_static" / "js" / "score_search.js")
        for i in range(100):
            _write(self.output / f"page_{i}.html", page.format(i, "text " * 20_000))

        build_search_index(self.output)

        entry = json.loads((self.output / "_pagefind" / "pagefind-entry.json").read_text())
        self.assertEqual(entry["languages"]["en"]["page_count"], 100)

    def _fake_pagefind(self, on_add_file: str) -> Path:
        """Return a fake service: it answers NewIndex and runs the code *on_add_file* for any other message."""
        fake = self.root / "fake_pagefind"
        _write(fake, f'#!/bin/sh\nexec "{sys.executable}" "{fake}.py" "$@"\n')
        _write(
            self.root / "fake_pagefind.py",
            "import base64, json, sys\n"
            "def reply(message_id, payload):\n"
            "    body = json.dumps({'message_id': message_id, 'payload': payload}).encode()\n"
            "    sys.stdout.buffer.write(base64.b64encode(body) + b',')\n"
            "    sys.stdout.buffer.flush()\n"
            "def messages():\n"
            "    buffer = b''\n"
            "    while chunk := sys.stdin.buffer.read1(65536):\n"
            "        buffer += chunk\n"
            "        while b',' in buffer:\n"
            "            raw, buffer = buffer.split(b',', 1)\n"
            "            yield raw\n"
            "for raw in messages():\n"
            "    message = json.loads(base64.b64decode(raw))\n"
            "    if message['payload']['type'] == 'NewIndex':\n"
            "        reply(message['message_id'], {'type': 'NewIndex', 'index_id': 0})\n"
            "    else:\n" + textwrap.indent(on_add_file, "        "),
        )
        os.chmod(fake, 0o755)
        return fake

    def test_reports_an_error_reply_while_pages_are_still_being_sent(self) -> None:
        self._merge()
        for i in range(50):
            _write(self.output / f"big_{i}.html", "<html><body>" + "text " * 20_000 + "</body></html>")
        fake = self._fake_pagefind("reply(message['message_id'], {'type': 'Error', 'message': 'boom'})\nbreak\n")

        with self.assertRaisesRegex(RuntimeError, r"Pagefind failed on AddFile big_\d+\.html: boom"):
            build_search_index(self.output, pagefind=fake)

    def test_names_the_pending_request_when_pagefind_hangs(self) -> None:
        self._merge()
        fake = self._fake_pagefind("pass\n")

        with self.assertRaisesRegex(RuntimeError, r"did not answer AddFile dep/empty\.html within 0\.5s"):
            build_search_index(self.output, pagefind=fake, timeout=0.5)

    def test_sends_no_more_than_the_window_ahead_of_the_replies(self) -> None:
        self._merge()
        for i in range(PAGEFIND_WINDOW * 3):
            _write(self.output / f"page_{i}.html", "<html><body></body></html>")
        received = self.root / "received"
        fake = self._fake_pagefind(f"open({str(received)!r}, 'a').write('.')\n")

        with self.assertRaisesRegex(RuntimeError, "did not answer"):
            build_search_index(self.output, pagefind=fake, timeout=1)

        self.assertEqual(len(received.read_text()), PAGEFIND_WINDOW)

    def test_reports_an_unreadable_page_instead_of_waiting_for_pagefind(self) -> None:
        self._merge()
        (self.output / "z_bad.html").write_bytes(b"<html><body>\xff\xfe</body></html>")

        with self.assertRaises(UnicodeDecodeError):
            build_search_index(self.output, timeout=30)
