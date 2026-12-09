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

Requirement Checks
==================

Requirements are checked twice. Every requirements target checks itself with
TRLC and the version pins. The ``dependable_element`` then checks the links
across the levels.

.. list-table::
   :header-rows: 1
   :widths: 22 24 54

   * - Check
     - Runs in
     - Question
   * - :ref:`TRLC <requirements-trlc-checks>`
     - ``bazel test``, once per requirements target
     - Is every record well formed and does it match the ``ScoreReq`` model?
   * - :ref:`Version pins <requirements-version-pins>`
     - ``bazel test``, once per requirements target
     - Does every ``derived_from`` pin the current version of its parent?
   * - :ref:`ASIL coverage <requirements-asil-coverage>`
     - ``bazel test`` of the ``dependable_element``
     - Does every parent have a child with the same ``safety``?

.. _requirements-trlc-checks:

TRLC
----

Each ``assumed_system_requirements``, ``feature_requirements``,
``component_requirements`` and ``assumptions_of_use`` target is a test that
runs ``trlc --verify`` over its files, the ``ScoreReq`` model and its ``deps``:

.. code-block:: shell

   bazel test //my/package:my_feature_requirements

TRLC reads the model (``score_requirements_model.rsl``) as the definition of a
valid record. Everything the model states is checked; the model itself defines
no extra rules. Typical findings:

.. list-table::
   :header-rows: 1
   :widths: 20 30 50

   * - Mistake
     - In the record
     - TRLC message
   * - Unknown attribute
     - ``colour = "red"``
     - ``unknown symbol colour``
   * - Missing mandatory attribute
     - a ``FeatReq`` without ``derived_from``
     - ``required component derived_from (see score_requirements_model.rsl:64) is not defined``
   * - Value of the wrong type
     - ``version = "one"``
     - ``expected integer literal, encountered string literal instead``
   * - Unknown enum literal
     - ``safety = ScoreReq.Asil.C``
     - ``unknown symbol C``
   * - Frozen attribute changed
     - ``status = ScoreReq.Status.invalid``
     - ``cannot overwrite frozen component status``
   * - Reference to a missing record
     - ``derived_from = [Demo.ASR_999@1]``
     - ``unknown symbol ASR_999``
   * - Reference to the wrong level
     - a ``FeatReq`` deriving from a ``FeatReq``
     - ``expected reference of type [AssumedSystemReq], but FEAT_001 is of type FeatReq``
   * - Duplicate record
     - two records ``FEAT_001`` in one package
     - ``duplicate definition, previous definition at ...``

The same run also reports syntax errors, such as a missing brace or an
unterminated string, and linter warnings; see the
`TRLC linter guide <https://github.com/bmw-software-engineering/trlc/blob/main/documentation/linter.md>`_.
``--verify`` additionally analyses user-defined ``checks`` blocks. ``ScoreReq``
has none.

TRLC does not look at the content of a requirement or at the other levels:
whether a pin is current, or whether the ``safety`` values fit together, is
checked by the two plugin checks below. The TRLC language and its tooling are
documented in the `TRLC repository <https://github.com/bmw-software-engineering/trlc>`_
(``documentation/LRM.md``, ``TUTORIAL-CHECKS.md``).

.. _requirements-version-pins:

Version pins
------------

Every ``FeatReq`` and ``CompReq`` ``derived_from`` pins a parent version,
``[Package.Record@version]``. The check fails when the pin differs from the
parent's current ``version``, which is how a parent change reaches its children
(see :ref:`versioning <requirements-versioning>`):

.. code-block:: text

   MySeooc.FEAT_001 derived_from references MySeooc.ASR_001@1, but current version is 2

To fix it, review the child against the new parent text, adapt it if needed and
move the pin to the new version. Other versioned references, such as ``measures``
of a root cause assessment, are not covered.

.. _requirements-asil-coverage:

ASIL coverage
-------------

A parent (``AssumedSystemReq`` or ``FeatReq``) with downstream requirements needs
at least one direct child with the same ``safety`` value. The child is a
``FeatReq`` or ``CompReq`` whose ``derived_from`` names the parent. The check
runs once over all levels of the element: its ``requirements`` and those of its
components.

.. code-block:: text

   MySeooc.ASR_001 has ASIL B but no downstream requirement with the same ASIL: MySeooc.FEAT_001 (QM)

To fix it, keep the ASIL down the chain, or add a child that carries it. Parents
without children and ``AoU`` parents are not checked.

Severity
--------

``maturity = "development"`` turns the version-pin and ASIL-coverage failures into
warnings; see :doc:`../maturity_and_findings`. The default is ``"release"``.
A ``dependable_element`` sets its own ``maturity``; it does not change its
requirements targets. TRLC parse, resolution and model errors always fail.
To add a check of this kind, see :doc:`../../development/trlc_check_plugins`.

Requirements targets are always ``testonly``; the ``testonly`` argument is
deprecated and ignored, and is removed in 4.0.0. Non-test rules consuming them
must be ``testonly`` too. The ``<name>_test`` compatibility suite is deprecated,
``manual`` (excluded from wildcard tests) and removed in 4.0.0; use
``bazel test //pkg:<name>``. Arguments after ``--test_arg`` are passed on to
``trlc``. A ``$(locations)`` expansion of a requirements target
yields its test executable, not its TRLC files; wrap the target in a
``testonly`` filegroup to get them:

.. code-block:: starlark

   filegroup(name = "feature_req_files", srcs = [":my_feature_req"], testonly = True)
