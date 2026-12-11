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
"""The `maturity` attribute and the finding policy derived from it.

`release` findings fail; `development` findings are reported as warnings.
"""

RELEASE = "release"
DEVELOPMENT = "development"

def maturity_attr(doc):
    """Returns the `maturity` attribute with `doc` as its description."""
    return attr.string(
        default = RELEASE,
        values = [RELEASE, DEVELOPMENT],
        doc = doc,
    )

def is_development(maturity):
    """Returns True if findings only warn at this maturity."""
    return maturity == DEVELOPMENT

def maturity_metadata(maturity):
    """Returns the RST lines declaring the `maturity` of a page, to start the page with.

    sphinx_module_ext shows it as a stamp.
    """
    return [":score-maturity: " + maturity]

def tool_flag(maturity, flag):
    """Returns the tool flag that makes findings non-fatal during development."""
    return [flag] if is_development(maturity) else []

def report_violations(maturity, violations):
    """Warns about `violations` at development maturity, else fails with all of them.

    Args:
        maturity: Maturity policy controlling whether violations are fatal.
        violations: Diagnostic strings to report.
    """
    if not violations:
        return

    if is_development(maturity):
        for violation in violations:
            # buildifier: disable=print
            print("WARNING: " + violation)
    else:
        fail("\n".join(violations))
