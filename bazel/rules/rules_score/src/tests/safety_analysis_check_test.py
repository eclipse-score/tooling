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

"""Tests for the safety_analysis_check TRLC plugin."""

import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from dataclasses import dataclass, field
from unittest import mock

import trlc_check_runner
from python.runfiles import runfiles


def _model_rsl() -> str:
    rf = runfiles.Create()
    assert rf is not None
    for path in os.environ["SCORE_REQUIREMENTS_MODEL"].split():
        if path.endswith(".rsl"):
            resolved = rf.Rlocation(path)
            assert resolved is not None
            return resolved
    raise FileNotFoundError("no .rsl in SCORE_REQUIREMENTS_MODEL")


_RSL = _model_rsl()
_CHECK = "trlc_checks.safety_analysis_check"

_FM = """package Fm
import ScoreReq

ScoreReq.ApiMethod Api_{name} {{
    diagram = "d.puml"
    line = 1
    signatures = ["void f()"]
}}

ScoreReq.FailureMode Fm_{name} {{
{interface}    description = "Fixture."
    safety = ScoreReq.Asil.{safety}
    version = 1
    guidewords = [ScoreReq.Guideword.LossOfFunction]
    failureeffect = "Fixture."
}}
"""


def _fm_text(name, safety, interface=True):
    return _FM.format(
        name=name,
        safety=safety,
        interface=f"    interface = [Fm.Api_{name}]\n" if interface else "",
    )


_MEASURES = """package Meas
import ScoreReq

ScoreReq.AoU Aou_B {
    description = "Fixture."
    safety = ScoreReq.Asil.B
    version = 1
}

ScoreReq.AoU Aou_QM {
    description = "Fixture."
    safety = ScoreReq.Asil.QM
    version = 1
}

ScoreReq.AssumedSystemReq Asr_B {
    description = "Fixture."
    rationale = "Fixture."
    safety = ScoreReq.Asil.B
    version = 1
}
"""


def _fta(*root_causes):
    lines = ["package Fta", "import ScoreReq", "import Fm", ""]
    for name, fm in root_causes:
        lines += [
            f"ScoreReq.RootCause {name} {{",
            '    title = "T"',
            '    diagram = "d.puml"',
            "    line = 1",
            f"    failure_modes = [Fm.{fm}]",
            "}",
            "",
        ]
    return "\n".join(lines)


def _assessment(name, root_causes, measures, safety="B"):
    return (
        f"ScoreReq.RootCauseAssessment {name} {{\n"
        f"    root_causes = [{', '.join('Fta.' + r for r in root_causes)}]\n"
        f"    measures = [{', '.join(m + '@1' for m in measures)}]\n"
        f"    safety = ScoreReq.Asil.{safety}\n"
        '    rationale = "Fixture."\n'
        "    version = 1\n"
        "}\n"
    )


@dataclass
class _Fixture:
    """Content of the fixture files written by `_run`."""

    root_causes: tuple = (("Rc1", "Fm_A"),)
    fm_safety: str = "B"
    fm_interface: bool = True
    extra_records: str = ""
    extra_files: dict = field(default_factory=dict)


class SafetyAnalysisCheckTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self._tmp)

    def _write(self, name, text):
        path = os.path.join(self._tmp, name)
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(text)
        return path

    def _run(self, assessments, scoped=True, scope_keys=None, scope_overrides=None, warn_only=False, **content):
        content = _Fixture(**content)
        fm = self._write("fm.trlc", _fm_text("A", content.fm_safety, content.fm_interface))
        meas = self._write("meas.trlc", _MEASURES)
        fta = self._write("fta.trlc", _fta(*content.root_causes))
        # Parsed with the rest but outside every scope key.
        extra = [self._write(name, text) for name, text in content.extra_files.items()]
        asm = self._write(
            "asm.trlc",
            "package As\nimport ScoreReq\nimport Fta\nimport Meas\n\n" + assessments + content.extra_records,
        )
        argv = ["--no-lint", "--brief", "--check", _CHECK, "--log", os.path.join(self._tmp, "out.log")]
        if scoped:
            config_data = {"failure_modes": [fm], "assessments": [asm], "measures": [meas], "fta_events": [fta]}
            if scope_keys is not None:
                config_data = {key: value for key, value in config_data.items() if key in scope_keys}
            config_data.update(scope_overrides or {})
            config = self._write("config.json", json.dumps(config_data))
            argv += ["--check-config", config]
        if warn_only:
            argv.append("--warn-only")
        argv += [_RSL, fm, meas, fta, *extra, asm]
        with mock.patch.object(sys, "stderr", io.StringIO()):
            exit_code = trlc_check_runner.main(argv)
        with open(os.path.join(self._tmp, "out.log"), encoding="utf-8") as fh:
            return exit_code, fh.read()

    def test_consistent_analysis_passes(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B"], "QM") + _assessment("A2", ["Rc2"], ["Meas.Aou_QM"], "QM"),
            root_causes=(("Rc1", "Fm_A"), ("Rc2", "Fm_A")),
            fm_safety="QM",
        )
        self.assertEqual(exit_code, 0, report)

    def test_grouped_assessment_passes(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1", "Rc2"], ["Meas.Aou_B"]),
            root_causes=(("Rc1", "Fm_A"), ("Rc2", "Fm_A")),
        )
        self.assertEqual(exit_code, 0, report)

    def test_assumed_system_req_measure_passes(self):
        exit_code, report = self._run(_assessment("A1", ["Rc1"], ["Meas.Asr_B"]))
        self.assertEqual(exit_code, 0, report)

    def test_assumed_system_req_measure_asil_is_checked(self):
        exit_code, report = self._run(_assessment("A1", ["Rc1"], ["Meas.Asr_B"], safety="D"))
        self.assertNotEqual(exit_code, 0)
        self.assertIn("RootCauseAssessment As.A1 has ASIL D, above ASIL B of measure Meas.Asr_B", report)

    def test_assessment_without_measures_passes(self):
        exit_code, report = self._run(_assessment("A1", ["Rc1"], []))
        self.assertEqual(exit_code, 0, report)

    def test_root_cause_with_failure_mode_outside_scope_fails(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B"]),
            root_causes=(("Rc1", "Fm_Out"),),
            extra_files={"fm_out.trlc": _fm_text("Out", "B")},
        )
        self.assertNotEqual(exit_code, 0)
        self.assertIn("RootCause Fta.Rc1 references failure mode Fm.Fm_Out, which is not in failure_modes", report)

    def test_assessment_of_root_cause_not_generated_fails(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1", "Rc_Other"], ["Meas.Aou_B"]),
            extra_files={"fta_other.trlc": _fta(("Rc_Other", "Fm_A"))},
        )
        self.assertNotEqual(exit_code, 0)
        self.assertIn(
            "RootCauseAssessment As.A1 references root cause Fta.Rc_Other, which is not generated by the fault trees",
            report,
        )

    def test_root_cause_in_two_assessments_fails(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B", "Meas.Aou_QM"]) + _assessment("A2", ["Rc1"], []),
        )
        self.assertNotEqual(exit_code, 0)
        self.assertIn("RootCause Fta.Rc1 is listed by several assessments: As.A1, As.A2", report)

    def test_assessment_asil_below_failure_mode_fails(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B", "Meas.Aou_QM"], safety="QM"),
        )
        self.assertNotEqual(exit_code, 0)
        self.assertIn("RootCauseAssessment As.A1 has ASIL QM, below ASIL B of failure mode Fm.Fm_A", report)

    def test_assessment_asil_above_measure_fails(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B", "Meas.Aou_QM"], safety="D"),
        )
        self.assertNotEqual(exit_code, 0)
        self.assertIn("RootCauseAssessment As.A1 has ASIL D, above ASIL QM of measure Meas.Aou_QM", report)

    def test_measure_outside_scope_fails(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B"]),
            scope_overrides={"measures": []},
        )
        self.assertNotEqual(exit_code, 0)
        self.assertIn(
            "RootCauseAssessment As.A1 lists measure Meas.Aou_B, "
            "which is not an AoU, CompReq or AssumedSystemReq of safety_measures",
            report,
        )

    def test_failure_mode_without_interface_fails(self):
        exit_code, report = self._run(_assessment("A1", ["Rc1"], ["Meas.Aou_B"]), fm_interface=False)
        self.assertNotEqual(exit_code, 0)
        self.assertIn("FailureMode Fm.Fm_A has no interface", report)

    def test_failure_mode_without_interface_only_warns_when_warn_only(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B"]),
            fm_interface=False,
            warn_only=True,
        )
        self.assertEqual(exit_code, 0, report)
        self.assertIn("FailureMode Fm.Fm_A has no interface", report)

    def test_failure_mode_outside_scope_without_interface_passes(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B"]),
            fm_interface=False,
            scope_keys={"assessments", "measures", "fta_events"},
        )
        self.assertEqual(exit_code, 0, report)

    def test_foreign_record_in_assessments_file_fails(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B", "Meas.Aou_QM"]),
            extra_records=(
                '\nScoreReq.AoU Stray {\n    description = "x"\n    safety = ScoreReq.Asil.B\n    version = 1\n}\n'
            ),
        )
        self.assertNotEqual(exit_code, 0)
        self.assertIn("AoU As.Stray is in an assessments file", report)

    def test_without_scope_only_scope_free_checks_run(self):
        exit_code, report = self._run(_assessment("A1", ["Rc1"], ["Meas.Aou_B"]), scoped=False)
        self.assertEqual(exit_code, 0, report)

    def test_missing_assessment_scope_disables_assessment_checks(self):
        assessments = _assessment("A1", ["Rc1"], ["Meas.Aou_B"]) + _assessment("A2", ["Rc1"], [])
        exit_code, report = self._run(
            assessments,
            scope_keys={"failure_modes", "measures", "fta_events"},
        )
        self.assertEqual(exit_code, 0, report)

    def test_warn_only_reports_plugin_findings_as_warnings(self):
        exit_code, report = self._run(
            _assessment("A1", ["Rc1"], ["Meas.Aou_B"], safety="QM"),
            warn_only=True,
        )
        self.assertEqual(exit_code, 0, report)
        self.assertIn("warning", report.lower())
        self.assertNotIn("error:", report.lower())


if __name__ == "__main__":
    unittest.main()
