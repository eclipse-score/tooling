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
"""Tests for the deprecated RST-to-TRLC compatibility converter."""

import unittest

from rst_to_trlc import parse_directives, render_trlc


class RstToTrlcTest(unittest.TestCase):
    def test_converts_requirement_and_versioned_reference(self):
        source = """\
.. feat_req:: Read value
   :id: FEAT_READ
   :safety: ASIL_B
   :derived_from: ASR_INPUT[version==2]
   :version: 3

   The component shall return the stored value.
"""
        directives = parse_directives(source)
        converted = render_trlc(directives, "FeaturePackage", "SystemPackage")

        self.assertIn("ScoreReq.FeatReq FEAT_READ {", converted)
        self.assertIn('description = "The component shall return the stored value."', converted)
        self.assertIn("derived_from = [SystemPackage.ASR_INPUT@2]", converted)
        self.assertIn("version     = 3", converted)

    def test_empty_safety_means_qm(self):
        """Given a directive with a blank :safety: / When rendered / Then the record is QM."""
        source = """\
.. comp_req:: Read value
   :id: COMP_READ
   :safety:

   The component shall return the stored value.
"""
        converted = render_trlc(parse_directives(source), "CompPackage", "SystemPackage")

        self.assertIn("safety      = ScoreReq.Asil.QM", converted)

    def test_rejects_asil_a_naming_allowed_values(self):
        """Given a directive with ASIL_A / When rendered / Then the error names the allowed values."""
        source = """\
.. comp_req:: Read value
   :id: COMP_READ
   :safety: ASIL_A

   The component shall return the stored value.
"""
        with self.assertRaises(ValueError) as raised:
            render_trlc(parse_directives(source), "CompPackage", "SystemPackage")

        message = str(raised.exception)
        self.assertIn("COMP_READ", message)
        self.assertIn("ASIL_A", message)
        self.assertIn("QM, ASIL_B, ASIL_D", message)


if __name__ == "__main__":
    unittest.main()
