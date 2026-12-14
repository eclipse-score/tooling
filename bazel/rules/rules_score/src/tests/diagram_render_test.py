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
"""Unit tests for diagram_render, with the real PlantUML. Sequence diagrams only: they need no dot."""

import contextlib
import io
import os
import tempfile
import unittest
from pathlib import Path

from diagram_render import prepare, render
from python.runfiles import Runfiles


def _command() -> list[str]:
    paths = os.environ["PLANTUML_RLOCATIONS"].split()
    runfiles = Runfiles.Create()
    assert runfiles is not None
    launcher = next(path for path in paths if not path.endswith(".jar"))
    return [str(runfiles.Rlocation(launcher)), "-nometadata", "-charset", "utf-8"]


class TestPrepare(unittest.TestCase):
    def test_marks_each_arch_ref_with_its_line(self) -> None:
        uml = "@startuml\nref over A : arch-ref one\nref over A, B\n  arch-ref two\nend ref\n@enduml\n"

        self.assertEqual(
            prepare(uml),
            "@startuml\nref over A : [[#score-ref-2 arch-ref one]]\n"
            "ref over A, B\n  [[#score-ref-3 arch-ref two]]\nend ref\n@enduml\n",
        )

    def test_blanks_window_end_markers_and_keeps_the_line_count(self) -> None:
        uml = "@startuml\nref over A : score-window-end\nA -> B\n  ref over A, B : score-window-end\n@enduml\n"

        self.assertEqual(prepare(uml), "@startuml\n\nA -> B\n\n@enduml\n")

    def test_leaves_other_text_alone(self) -> None:
        uml = "@startuml\nref over A : see below\nA -> B : arch-ref x\n@enduml\n"

        self.assertEqual(prepare(uml), uml)


class TestRender(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "src").mkdir()

    def _write(self, path: str, text: str) -> str:
        """Write *text* as source file of the docs tree path *path*; the source dir is not the tree."""
        source = self.root / "src" / path.replace("/", "_")
        source.write_text(text, encoding="utf-8")
        return str(source)

    def _render(self, *umls: str, command: list[str] | None = None, files: dict[str, str] | None = None) -> list[bytes]:
        """Draw *umls* as `pkg/<n>.puml`; *files* are more sources of the tree, by path."""
        tree = {path: self._write(path, text) for path, text in (files or {}).items()}
        diagrams = []
        for index, uml in enumerate(umls):
            path = f"pkg/{index}.puml"
            tree[path] = self._write(path, uml)
            diagrams.append({"source": tree[path], "path": path, "svg": str(self.root / f"{index}.svg")})
        render(diagrams, tree, command or _command())
        return [Path(diagram["svg"]).read_bytes() for diagram in diagrams]

    def test_draws_each_diagram(self) -> None:
        first, second = self._render("@startuml name\nA -> B : one\n@enduml\n", "A -> B : two")

        self.assertIn(b"one", first)
        self.assertIn(b"two", second)
        self.assertNotIn(b"two", first)

    def test_include_resolves_in_the_docs_tree_not_next_to_the_source(self) -> None:
        (svg,) = self._render(
            "@startuml\n!include part.iuml\n!include ../shared/other.iuml\n@enduml\n",
            files={"pkg/part.iuml": "A -> B : from include\n", "shared/other.iuml": "B -> A : from shared\n"},
        )

        self.assertIn(b"from include", svg)
        self.assertIn(b"from shared", svg)

    def test_empty_svg_when_an_include_is_drawn_differently_by_sphinx(self) -> None:
        (svg,) = self._render(
            "@startuml\n!include part.iuml\n@enduml\n",
            files={"pkg/part.iuml": "!include deep.iuml\n", "pkg/deep.iuml": "A -> B : <img:logo.png>\n"},
        )

        self.assertEqual(svg, b"")

    def test_empty_svg_for_what_sphinx_has_to_draw(self) -> None:
        empty = self._render(
            "@startuml\nA -> B : <img:logo.png>\n@enduml\n",
            "@startuml\ntitle %date()\nA -> B\n@enduml\n",
            "@startuml\nA -> B\n@enduml\n@startuml\nA -> B\n@enduml\n",
            "@startuml\nA -> B\n",
        )

        self.assertEqual(empty, [b""] * 4)

    def test_a_rejected_diagram_fails_and_is_named(self) -> None:
        with self.assertRaisesRegex(SystemExit, r"0\.puml: (?s:.)*ERROR"):
            self._render("this is ( wrong")

    def test_keeps_a_diagram_that_only_logs(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()) as log:
            (svg,) = self._render("@startuml\n!log a note\nA -> B : drawn\n@enduml\n")

        self.assertIn(b"drawn", svg)
        self.assertIn("a note", log.getvalue())

    def test_a_log_line_that_looks_like_a_stack_frame_is_no_failure(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()):
            (svg,) = self._render("@startuml\n!log   at foo(bar)\nA -> B : drawn\n@enduml\n")

        self.assertIn(b"drawn", svg)

    def test_a_crash_of_plantuml_fails(self) -> None:
        fake = self.root / "plantuml"
        fake.write_text(
            "#!/bin/sh\nread -r line\n"
            "printf 'java.lang.IllegalStateException\\n\\tat net.sourceforge.plantuml.Run.main(Run.java:1)\\n' >&2\n"
            "echo '<svg/>@@score-plantuml-end@@'\nexec cat >/dev/null\n",
            encoding="utf-8",
        )
        fake.chmod(0o755)

        with self.assertRaisesRegex(SystemExit, "Run.java"):
            self._render("A -> B", command=[str(fake)])

    def test_fails_without_plantuml(self) -> None:
        with self.assertRaisesRegex(SystemExit, "no-plantuml"):
            self._render("A -> B", command=[str(self.root / "no-plantuml")])


if __name__ == "__main__":
    unittest.main()
