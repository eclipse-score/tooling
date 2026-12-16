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
import json
import os
import tempfile
import unittest
from pathlib import Path

from diagram_render import prepare, render
from plantuml_process import _parse_rejection
from python.runfiles import Runfiles


def _command() -> list[str]:
    paths = os.environ["PLANTUML_RLOCATIONS"].split()
    runfiles = Runfiles.Create()
    assert runfiles is not None
    launcher = next(path for path in paths if not path.endswith(".jar"))
    metamodel_path = runfiles.Rlocation(os.environ["FTA_METAMODEL_RLOCATION"])
    assert metamodel_path is not None
    metamodel = Path(metamodel_path).parent
    return [
        str(runfiles.Rlocation(launcher)),
        f"--jvm_flag=-Dplantuml.include.path={metamodel}",
        "-nometadata",
        "-charset",
        "utf-8",
    ]


class TestRejectionParsing(unittest.TestCase):
    def test_parses_plantuml_line_relative_to_the_start_line(self) -> None:
        messages = "ERROR\n2\nSyntax Error\nError line 3 in standard input"

        self.assertEqual(_parse_rejection(messages, start_line=1), (3, "Syntax Error"))
        self.assertEqual(_parse_rejection(messages, start_line=3), (5, "Syntax Error"))
        self.assertEqual(_parse_rejection(messages, start_line=0), (2, "Syntax Error"))

    def test_uses_raw_stderr_when_error_block_cannot_be_parsed(self) -> None:
        messages = "ERROR\nunknown\nunparsed PlantUML output"

        self.assertEqual(_parse_rejection(messages, start_line=1), (None, messages))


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

    def _render(
        self,
        *umls: str,
        command: list[str] | None = None,
        files: dict[str, str] | None = None,
        warn_only: bool = False,
        origins: dict[str, str] | None = None,
    ) -> list[bytes]:
        """Draw *umls* as `pkg/<n>.puml`; *files* are more sources of the tree, by path."""
        tree = {path: self._write(path, text) for path, text in (files or {}).items()}
        diagrams = []
        for index, uml in enumerate(umls):
            path = f"pkg/{index}.puml"
            tree[path] = self._write(path, uml)
            diagrams.append({"source": tree[path], "path": path, "svg": str(self.root / f"{index}.svg")})
            if origins and path in origins:
                diagrams[-1]["origin"] = origins[path]
        sarif = self.root / "render.sarif"
        render(diagrams, tree, command or _command(), warn_only=warn_only, sarif_path=str(sarif))
        self.sarif = json.loads(sarif.read_text(encoding="utf-8"))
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

    def test_release_lists_each_rejection_with_source_location(self) -> None:
        with self.assertRaises(SystemExit) as error:
            self._render("this is ( wrong", "A -> B : still drawn", "@startuml\nthis is ( wrong\n@enduml")

        message = str(error.exception)
        self.assertRegex(message, r"pkg/0\.puml:1: .+")
        self.assertRegex(message, r"pkg/2\.puml:2: .+")
        self.assertNotIn("ERROR", message)

    def test_development_keeps_error_svg_and_continues_drawing(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()) as log:
            rejected, valid = self._render("this is ( wrong", "A -> B : drawn after error", warn_only=True)

        self.assertIn(b"Syntax Error?", rejected)
        self.assertIn(b"drawn after error", valid)
        self.assertIn("WARNING: pkg/0.puml:1:", log.getvalue())

    def test_development_writes_sarif_for_each_rejection(self) -> None:
        self._render("this is ( wrong", "@startuml\nA -> B\nthis is ( wrong\n@enduml", warn_only=True)

        self.assertEqual(self.sarif["version"], "2.1.0")
        results = self.sarif["runs"][0]["results"]
        self.assertEqual(len(results), 2)
        self.assertEqual([result["ruleId"] for result in results], ["plantuml.syntax", "plantuml.syntax"])
        self.assertEqual([result["level"] for result in results], ["warning", "warning"])
        locations = [result["locations"][0]["physicalLocation"] for result in results]
        self.assertEqual([location["artifactLocation"]["uri"] for location in locations], ["pkg/0.puml", "pkg/1.puml"])
        self.assertEqual([location["region"]["startLine"] for location in locations], [1, 3])
        self.assertTrue(all(result["message"]["text"] for result in results))

    def test_rejection_line_counts_from_the_start_line_not_the_file_top(self) -> None:
        self._render("' one\n' two\n@startuml\nA -> B\nthis is ( wrong\n@enduml", warn_only=True)

        region = self.sarif["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["region"]
        self.assertEqual(region["startLine"], 5)

    def test_findings_name_the_origin_of_the_diagram(self) -> None:
        self._render("this is ( wrong", warn_only=True, origins={"pkg/0.puml": "real/dir/fta.puml"})

        location = self.sarif["runs"][0]["results"][0]["locations"][0]["physicalLocation"]
        self.assertEqual(location["artifactLocation"]["uri"], "real/dir/fta.puml")

    def test_rejection_without_line_when_the_error_may_be_in_an_included_file(self) -> None:
        self._render(
            "@startuml\n!include part.iuml\n@enduml\n", files={"pkg/part.iuml": "this is ( wrong\n"}, warn_only=True
        )

        result = self.sarif["runs"][0]["results"][0]
        self.assertNotIn("region", result["locations"][0]["physicalLocation"])
        self.assertIn("(in the diagram or a file it includes)", result["message"]["text"])

    def test_no_rejections_writes_valid_empty_sarif(self) -> None:
        self._render("A -> B : valid", warn_only=True)

        self.assertEqual(self.sarif["version"], "2.1.0")
        self.assertEqual(self.sarif["runs"][0]["results"], [])

    def test_fta_include_resolves_via_include_path(self) -> None:
        (svg,) = self._render(
            "!include fta_metamodel.puml\n"
            '$FailureMode("Failure", "Example.Failure")\n'
            '$OrGate("og", "Example.Failure")\n'
            '$RootCause("Cause", "cause", "og")\n',
        )

        self.assertIn(b"<svg", svg)

    def test_keeps_a_diagram_that_only_logs(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()) as log:
            (svg,) = self._render("@startuml\n!log a note\nA -> B : drawn\n@enduml\n")

        self.assertIn(b"drawn", svg)
        self.assertIn("a note", log.getvalue())

    def test_other_messages_of_a_rejected_diagram_are_still_printed(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()) as log:
            self._render("@startuml\n!log kept note\nthis is ( wrong\n@enduml", warn_only=True)

        self.assertIn("kept note", log.getvalue())
        self.assertNotIn("Error line", log.getvalue().split("WARNING")[0])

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
            self._render("A -> B", command=[str(fake)], warn_only=True)

    def test_fails_without_plantuml(self) -> None:
        with self.assertRaisesRegex(SystemExit, "no-plantuml"):
            self._render("A -> B", command=[str(self.root / "no-plantuml")], warn_only=True)


if __name__ == "__main__":
    unittest.main()
