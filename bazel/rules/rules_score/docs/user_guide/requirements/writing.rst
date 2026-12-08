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

Writing Good Requirements
=========================

The rules check that requirements are *well-formed and traceable*, not that they
are *well-written*. The authoritative writing rules are the
`Requirements Writing Guidelines <https://github.com/eclipse-score/tooling/blob/main/validation/ai_checker/guidelines/requirements/requirements_guidelines.md>`_
(also applied by the AI quality check below) and the S-CORE
`Requirements Engineering process area <https://eclipse-score.github.io/process_description/main/process_areas/requirements_engineering/index.html>`_.
The essentials:

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Well-formed records can still be vague. Verifiable, atomic requirements
      are what tests and reviews can be traced to.

   .. grid-item-card:: :octicon:`tools;1em` How

      Use the sentence template and the quality criteria below, and run the AI
      quality check on the requirements.

   .. grid-item-card:: :octicon:`verified;1em` Result

      Requirements that one reader interprets one way and that a test or review
      can objectively pass or fail.

Sentence template
-----------------

Every requirement follows one structure — **subject** *shall* **verb** [*object*]
[*parameter*] [*condition*] — with at least one of object, parameter or condition:

    The component *shall* detect if a key-value pair got corrupted and set its status to
    ``INVALID`` during every restart of the SW platform.

Quality criteria
----------------

- **Unambiguous** — one interpretation. Prefer glossary nouns over pronouns and
  vague words (*fast*, *efficient*, *as appropriate*).
- **Verifiable** — a test or review can objectively pass or fail it.
- **Atomic** — one ``shall``; split "and"/"or" and unbounded lists (*etc.*).
- **Consistent** — no contradiction with other requirements.
- **Complete** — subject, verb and one of object/parameter/condition, specified
  *at its own level* without pre-empting lower-level detail.
- **Necessary** — traces to a parent or a ``rationale``.

Use *shall* for obligations; put non-normative notes in ``note``, not
``description``. Keep implementation detail out of system and feature
requirements — but an *intentional* design constraint (a mandated transport,
mechanism or safety property) is a legitimate requirement.

.. code-block:: text

    # Weak — unverifiable, multi-concern, leaks implementation
    "The manager should quickly handle values and store them efficiently in a hash map."
    # Better — atomic, verifiable, follows the template
    "The numeric value manager shall return the most recently stored uint8_t value on every read access."

Choosing the level
------------------

Levels differ by **scope and observer**, not wording:

- **AssumedSystemReq** — the need comes from *outside* the SEooC; the SEooC is a black box.
- **FeatReq** — spans **several** components of one feature; phrased against the
  public interface, solution-neutral.
- **CompReq** — implementable and testable **inside one component**.

If the level is unclear, discuss the boundary with the requirements owner; it
drives allocation and traceability.

Refining a parent into children
-------------------------------

``derived_from`` is a refinement claim:

- each child is a narrower, consistent refinement of its parent;
- the children together are **sufficient** to satisfy the parent;
- a child inherits the parent's ``safety`` unless a lower value is justified
  (the :ref:`ASIL coverage check <requirements-asil-coverage>` requires one
  direct child with the same value);
- on any content change, bump ``version`` and re-pin every child (``@1`` → ``@2``).

AI-powered quality check
------------------------

``trlc_requirements_ai_test`` evaluates the *quality* of each requirement against
the guidelines above (clarity, testability, completeness). LLM results are not
deterministic, so do not run it in CI; tag it ``manual``.

.. code-block:: starlark

    load("@score_tooling//validation/ai_checker:ai_checker.bzl", "trlc_requirements_ai_test")

    trlc_requirements_ai_test(
        name = "feature_requirements_ai_check",
        reqs = [":feature_requirements"],
        score_threshold = "6.0",
        tags = ["manual"],
    )

.. code-block:: shell

    bazel test //my/package:feature_requirements_ai_check

Prerequisite: a GitHub Copilot licence (default) or a custom AI model set through
``_custom_ai_model``; see the
`AI checker README <https://github.com/eclipse-score/tooling/blob/main/validation/ai_checker/README.md>`_.
