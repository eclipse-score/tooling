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
"""score_lobster.css styles the policy diagram by the attributes LOBSTER's render_svg writes."""

import re
import unittest

import score_theme
from lobster.common.policy_graph import PolicyEdge, PolicyNode, render_svg

CSS = (score_theme.ASSETS / "css" / "score_lobster.css").read_text(encoding="utf-8")


def _policy_svg() -> str:
    nodes = [
        PolicyNode("a", "A", href="a.html", detail="Requirements", ratio=100.0),
        PolicyNode("b", "B", href="b.html", detail="Activity", ratio=60.0),
        PolicyNode("c", "C", href="c.html", detail="Activity", ratio=10.0),
    ]
    return render_svg(nodes, [PolicyEdge("a", "b"), PolicyEdge("a", "c")])


class ScoreLobsterCssTest(unittest.TestCase):
    def test_stylesheet_is_loaded_by_the_theme(self) -> None:
        self.assertIn("css/score_lobster.css", score_theme.CSS_FILES)

    def test_every_attribute_selector_matches_the_diagram(self) -> None:
        selectors = re.findall(r'\[([\w-]+)="([^"]*)"\]', CSS)
        self.assertGreater(len(selectors), 10)
        svg = _policy_svg()
        for name, value in selectors:
            self.assertIn(f'{name}="{value}"', svg, f"render_svg no longer writes [{name}={value}]")

    def test_colours_come_from_the_theme(self) -> None:
        without_selectors = re.sub(r'\[[\w-]+="[^"]*"\]', "", CSS)
        self.assertNotRegex(without_selectors, r"#[0-9a-fA-F]{3,8}\b")


if __name__ == "__main__":
    unittest.main()
