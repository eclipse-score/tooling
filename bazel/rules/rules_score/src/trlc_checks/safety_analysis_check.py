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

"""Consistency checks of one ``safety_analysis``.

Findings:

* a failure mode of the analysis has no ``interface``;
* a ``RootCause`` references a failure mode that is not one of the analysis;
* a record that is not a ``RootCauseAssessment`` is in an assessments file;
* an assessment references a root cause the fault trees do not generate;
* an assessment lists a measure that is not an own ``AoU`` / ``CompReq`` / ``AssumedSystemReq`` of the analysis;
* an assessment ASIL is below that of a failure mode of its root causes or above that of a measure;
* a root cause is listed by several assessments.

Measure version pins and the assessment of every own ``AoU`` are traced by the
``dependable_element`` lobster report.

Which records belong to the analysis is read from the ``--check-config`` JSON file
(``failure_modes``, ``assessments``, ``measures`` and ``fta_events``: lists of file
paths). A scope key that is absent disables the checks relying on it.
Run it with ``trlc_check_runner --check trlc_checks.safety_analysis_check``.
"""

import os

from trlc import ast

from trlc_checks import Options

_ASIL_ORDER = ("QM", "B", "D")


def _fqn(obj):
    return obj.n_package.name + "." + obj.name


def _paths(config, key):
    files = config.get(key)
    return None if files is None else {os.path.abspath(f) for f in files}


def _in_scope(obj, paths):
    return paths is not None and os.path.abspath(obj.location.file_name) in paths


def _measures(assessment):
    return [m["item"] for m in assessment.to_python_dict().get("measures") or []]


def _asil_findings(fqn, assessment, records):
    """ASIL violations of one assessment; unresolved references are skipped."""
    fields = assessment.to_python_dict()
    safety = fields["safety"]
    rank = _ASIL_ORDER.index(safety)
    findings = []
    for rc_fqn in fields.get("root_causes") or []:
        root_cause = records.get(rc_fqn)
        for fm_fqn in (root_cause.to_python_dict().get("failure_modes") or []) if root_cause else []:
            fm = records.get(fm_fqn)
            if fm is not None and _ASIL_ORDER.index(fm.to_python_dict()["safety"]) > rank:
                findings.append(
                    "RootCauseAssessment %s has ASIL %s, below ASIL %s of failure mode %s of root cause %s"
                    % (fqn, safety, fm.to_python_dict()["safety"], fm_fqn, rc_fqn)
                )
    for measure_fqn in _measures(assessment):
        measure = records.get(measure_fqn)
        if measure is not None and _ASIL_ORDER.index(measure.to_python_dict()["safety"]) < rank:
            findings.append(
                "RootCauseAssessment %s has ASIL %s, above ASIL %s of measure %s"
                % (fqn, safety, measure.to_python_dict()["safety"], measure_fqn)
            )
    return findings


def check(symbols, mh, options=Options()):
    """TRLC check plugin: True if the safety analysis is consistent."""
    records = {}
    for package in symbols.values(ast.Package):
        for obj in package.symbols.values(ast.Record_Object):
            records[_fqn(obj)] = obj

    assessment_files = _paths(options.config, "assessments")
    failure_mode_files = _paths(options.config, "failure_modes")
    measure_files = _paths(options.config, "measures")
    fta_event_files = _paths(options.config, "fta_events")

    ok = True

    def error(obj, message):
        nonlocal ok
        if options.warn_only:
            mh.warning(obj.location, message)
        else:
            mh.error(obj.location, message, fatal=False)
        ok = False

    listed_by = {}
    for fqn, obj in records.items():
        kind = obj.n_typ.name
        if kind != "RootCauseAssessment" and assessment_files and _in_scope(obj, assessment_files):
            error(obj, "%s %s is in an assessments file; only RootCauseAssessment records belong there" % (kind, fqn))
        elif kind == "FailureMode" and failure_mode_files is not None and _in_scope(obj, failure_mode_files):
            if not obj.to_python_dict().get("interface"):
                error(obj, "FailureMode %s has no interface; list the public API methods it affects" % fqn)
        elif kind == "RootCause" and fta_event_files is not None and _in_scope(obj, fta_event_files):
            for fm_fqn in obj.to_python_dict().get("failure_modes") or []:
                fm = records.get(fm_fqn)
                if fm is not None and failure_mode_files is not None and not _in_scope(fm, failure_mode_files):
                    error(obj, "RootCause %s references failure mode %s, which is not in failure_modes" % (fqn, fm_fqn))
        elif kind == "RootCauseAssessment" and assessment_files is not None and _in_scope(obj, assessment_files):
            fields = obj.to_python_dict()
            for rc_fqn in dict.fromkeys(fields.get("root_causes") or []):
                listed_by.setdefault(rc_fqn, []).append(fqn)
                rc = records.get(rc_fqn)
                if rc is not None and fta_event_files is not None and not _in_scope(rc, fta_event_files):
                    error(
                        obj,
                        "RootCauseAssessment %s references root cause %s, which is not generated by the fault trees"
                        % (fqn, rc_fqn),
                    )
            for pin in fields.get("measures") or []:
                measure_fqn = pin["item"]
                measure = records.get(measure_fqn)
                if measure is not None and measure_files is not None and not _in_scope(measure, measure_files):
                    error(
                        obj,
                        "RootCauseAssessment %s lists measure %s, which is not an AoU, CompReq or AssumedSystemReq of safety_measures"
                        % (fqn, measure_fqn),
                    )
            for finding in _asil_findings(fqn, obj, records):
                error(obj, finding)

    for rc_fqn, assessment_fqns in sorted(listed_by.items()):
        if len(assessment_fqns) > 1:
            error(
                records[assessment_fqns[0]],
                "RootCause %s is listed by several assessments: %s" % (rc_fqn, ", ".join(sorted(assessment_fqns))),
            )

    return ok
