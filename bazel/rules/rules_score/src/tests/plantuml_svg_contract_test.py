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
"""The parts of PlantUML's SVG output that the diagram links rely on.

PlantUML does not document them; upgrade it only with this test green.
"""

import os
import shlex
import subprocess
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

from python.runfiles import Runfiles
from sphinx_conf_helpers import check_graphviz_dot, resolve_graphviz_dot, resolve_plantuml_command

_SVG = "{http://www.w3.org/2000/svg}"
_HREF = "{http://www.w3.org/1999/xlink}href"


def _rlocation(variable: str) -> str:
    runfiles = Runfiles.Create()
    assert runfiles is not None
    paths = os.environ[variable].split()
    return str(runfiles.Rlocation(next(path for path in paths if not path.endswith(".jar"))))


def _plantuml_command() -> list[str]:
    os.environ["PLANTUML_BIN"] = _rlocation("PLANTUML_RLOCATIONS")
    os.environ["GRAPHVIZ_DOT"] = _rlocation("GRAPHVIZ_DOT_RLOCATION")
    dot = resolve_graphviz_dot()
    command = resolve_plantuml_command()
    assert dot is not None
    assert command is not None
    check_graphviz_dot(dot)
    return [*shlex.split(command), "-nometadata", "-charset", "utf-8", "-tsvg", "-pipe"]


_COMPONENTS = """@startuml comp
package "Safety Layer" as sl {
  component "Core" as comp
}
component lib.so
component "A::B"
component "Label" as N
url of N is [[#card]]
component P [[#card2 text]]
comp --> lib.so
@enduml
"""

_CLASSES = """@startuml cls
class "Klass" as K
class a::Plain
class a.Foo
class b.Foo
@enduml
"""

# The first call is on line 9 of the file, 6 lines below `@startuml`.
_SEQUENCE = """' header
' comment
@startuml seq
autonumber
participant App
participant "Label" as sl

' a comment counts as a line
App -> sl : Get(key)
ref over App, sl : [[#score-ref-10 arch-ref get_detail]]
App -> sl : First()\\nsecond line
!include part.iuml
@enduml
"""

# The call is on line 2 of the file.
_INCLUDED = "' header\nApp -> sl : Included()\n"

# The call is on line 3 of the diagram, and one on line 3 of what it includes.
_CAST = "participant App\nparticipant sl\nApp -> sl : FromCast()\n"
_BELOW_INCLUDE = "@startuml\n!include cast.iuml\nApp -> sl : Get()\n@enduml\n"

# The call is on line 2 of the file.
_WITHOUT_START = "' header\nApp -> sl : Bare()\n"

# The call is on line 3 of the file.
_INDENTED_START = "' header\n  @startuml\nApp -> sl : Indented()\n  @enduml\n"

# Self, reply and return messages, from line 1 below `@startuml`.
_OTHER_MESSAGES = (
    "@startuml\nA -> A : self()\nA -> B : call()\nB --> A : reply()\nB -> B : other()\nreturn done\n@enduml\n"
)

_FTA = """@startuml
!include fta_metamodel.puml
$FailureMode("Service lost", "Demo.ServiceLost")
$OrGate("ServiceGate", "Demo.ServiceLost")
$TransferInGate("Demo.ChannelBroken", "ServiceGate")
$TransferInGate("Overload", "Demo.ChannelBroken.Overload", "OverloadIn", "ServiceGate")
$TransferInGate("Overload", "Demo.ChannelBroken.Overload", "SecondIn", "ServiceGate")
$TransferOutEvent("Shared clock", "SharedClock")
url of Demo.ChannelBroken is [[#whole-tree]]
url of OverloadIn is [[#overload]]
url of SecondIn is [[#overload]]
@enduml
"""


class TestSvgContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        command = _plantuml_command()
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        Path(tmp.name, "part.iuml").write_text(_INCLUDED, encoding="utf-8")
        Path(tmp.name, "cast.iuml").write_text(_CAST, encoding="utf-8")
        Path(tmp.name, "fta_metamodel.puml").write_bytes(Path(_rlocation("FTA_METAMODEL_RLOCATION")).read_bytes())

        def draw(uml: str) -> ET.Element:
            result = subprocess.run(command, input=uml.encode(), capture_output=True, cwd=tmp.name, check=False)
            if result.returncode:
                raise AssertionError(result.stderr.decode(errors="replace"))
            return ET.fromstring(result.stdout)

        cls.components = draw(_COMPONENTS)
        cls.classes = draw(_CLASSES)
        cls.sequence = draw(_SEQUENCE)
        cls.below_include = draw(_BELOW_INCLUDE)
        cls.without_start = draw(_WITHOUT_START)
        cls.indented_start = draw(_INDENTED_START)
        cls.other_messages = draw(_OTHER_MESSAGES)
        cls.fta = draw(_FTA)

    def _groups(self, root: ET.Element, kind: str) -> list[ET.Element]:
        return [group for group in root.iter(f"{_SVG}g") if group.get("class", "").split(" ")[0] == kind]

    def _names(self, root: ET.Element, kind: str) -> set[str]:
        return {group.get("data-qualified-name", "") for group in self._groups(root, kind)}

    def _texts(self, group: ET.Element) -> list[str]:
        return [text.text or "" for text in group.findall(f"{_SVG}text")]

    def test_component_names_are_qualified_and_the_alias_wins(self) -> None:
        self.assertEqual(self._names(self.components, "entity"), {"sl.comp", "lib.so", "A..B", "N", "P"})
        self.assertEqual(self._names(self.components, "cluster"), {"sl"})

    def test_class_names_are_qualified_and_the_alias_wins(self) -> None:
        self.assertEqual(self._names(self.classes, "entity"), {"K", "a..Plain", "a.Foo", "b.Foo"})

    def test_an_element_is_drawn_inside_its_group(self) -> None:
        (comp,) = [g for g in self._groups(self.components, "entity") if g.get("data-qualified-name") == "sl.comp"]

        self.assertEqual(comp.get("data-source-line"), "2")
        self.assertIsNotNone(comp.find(f"{_SVG}rect"))
        self.assertEqual(self._texts(comp), ["Core"])

    def test_page_anchor_links_are_drawn_as_they_are_written(self) -> None:
        links = list(self.components.iter(f"{_SVG}a"))

        self.assertEqual({a.get("href") for a in links}, {"#card", "#card2"})
        self.assertEqual({a.get(_HREF) for a in links}, {"#card", "#card2"})

    def test_legacy_and_explicit_transfers_render_as_distinct_linked_shapes(self) -> None:
        self.assertTrue({"OverloadIn", "SecondIn", "SharedClock"}.issubset(self._names(self.fta, "entity")))
        links = list(self.fta.iter(f"{_SVG}a"))
        self.assertCountEqual([link.get(_HREF) for link in links], ["#whole-tree", "#overload", "#overload"])
        texts = [node.text for node in self.fta.iter(f"{_SVG}text")]
        self.assertEqual(texts.count("Overload"), 2)
        self.assertIn("Shared clock", texts)

    def test_transfer_shapes_draw_their_triangle_sprite(self) -> None:
        shapes = {group.get("data-qualified-name"): group for group in self._groups(self.fta, "entity")}
        for name in ("Demo.ChannelBroken", "OverloadIn", "SecondIn", "SharedClock"):
            with self.subTest(name=name):
                self.assertTrue(list(shapes[name].iter(f"{_SVG}path")), f"{name} draws no sprite")

    def test_a_participant_has_head_and_tail_apart_from_the_lifeline(self) -> None:
        heads_and_tails = self._groups(self.sequence, "participant")

        self.assertEqual(sorted(g.get("data-qualified-name") for g in heads_and_tails), ["App", "App", "sl", "sl"])
        self.assertEqual(len(self._groups(self.sequence, "participant-lifeline")), 2)

    def _messages(self, root: ET.Element) -> list[tuple[str, list[str]]]:
        messages = [g for g in root.iter(f"{_SVG}g") if g.get("class") == "message"]
        return [(g.get("data-source-line", ""), self._texts(g)) for g in messages]

    def test_a_message_group_counts_its_line_from_startuml_and_has_the_label_after_the_number(self) -> None:
        self.assertEqual(
            self._messages(self.sequence),
            [
                ("6", ["1", "Get(key)"]),
                ("8", ["2", "First()", "second line"]),
                # An included file counts from its first line, which is 0.
                ("1", ["3", "Included()"]),
            ],
        )

    def test_self_reply_and_return_messages_are_message_groups_too(self) -> None:
        self.assertEqual(
            self._messages(self.other_messages),
            [("1", ["self()"]), ("2", ["call()"]), ("3", ["reply()"]), ("4", ["other()"]), ("5", ["done"])],
        )

    def test_an_include_leaves_the_lines_below_it_and_counts_its_own(self) -> None:
        self.assertEqual(self._messages(self.below_include), [("2", ["FromCast()"]), ("2", ["Get()"])])

    def test_without_a_startuml_at_column_0_the_first_line_is_1(self) -> None:
        self.assertEqual(self._messages(self.without_start), [("2", ["Bare()"])])
        self.assertEqual(self._messages(self.indented_start), [("3", ["Indented()"])])

    def test_an_arch_ref_link_wraps_its_text_after_the_ref_header(self) -> None:
        parent, index = next(
            (parent, index)
            for parent in self.sequence.iter()
            for index, child in enumerate(parent)
            if child.tag == f"{_SVG}a"
        )
        link, header = parent[index], parent[index - 1]

        self.assertEqual((link.get("href"), link.get(_HREF)), ("#score-ref-10", "#score-ref-10"))
        (text,) = link
        self.assertEqual((text.text, text.get("text-decoration")), ("arch-ref get_detail", "underline"))
        self.assertEqual(header.text, "ref")
        self.assertIsNotNone(header.get("fill"))


if __name__ == "__main__":
    unittest.main()
