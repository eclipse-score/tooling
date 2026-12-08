..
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

TRLC Check Plugins
==================

``dependable_element`` runs plugin checks once over the requirements of all
levels, and each requirements target runs a subset over its own records, with
``trlc_check_runner``, the ``trlc`` CLI extended with Python plugin
checks. They cover rules that need the reverse direction of ``derived_from``,
which TRLC model ``checks`` cannot see. The user-facing view is
:ref:`ASIL coverage <requirements-asil-coverage>` and
:ref:`version pins <requirements-version-pins>`.

Adding a check
--------------

#. Put a module with a function ``check(symbols, mh) -> bool`` into
   ``bazel/rules/rules_score/src/trlc_checks/``. Report findings through
   ``mh.error(location, message, fatal=False)`` and return ``False`` if there
   was one.
#. List the module in the ``srcs`` of the ``trlc_checks`` target in
   ``bazel/rules/rules_score/BUILD``.
#. Add ``trlc_checks.<module>`` to the default of the private ``_trlc_checks``
   attribute of ``dependable_element``. Each entry is passed to
   ``trlc_check_runner`` as ``--check MODULE[:FUNC]``; ``FUNC`` defaults to
   ``check``.
#. If the check is correct on the records of a single requirements target,
   also add it to ``_TRLC_CHECKS`` in ``private/requirements.bzl``. Checks that
   need all levels, such as ASIL coverage, stay element-only.

Existing checks live next to the template:
``asil_coverage_check.py`` and ``version_pin_check.py``.

Output
------

The runner runs in ``bazel test`` of the ``dependable_element`` and of each
requirements target (with ``_TRLC_CHECKS`` only, so the version-pin check runs
in both). Plugin findings fail the test unless that target has
``maturity = "development"`` (``--warn-only``); errors of ``trlc`` itself
(parse, resolve, model ``checks``) fail at every maturity.
