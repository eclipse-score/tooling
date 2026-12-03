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


if __name__ == "__main__":
    unittest.main()
