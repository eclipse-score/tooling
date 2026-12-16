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

Glossary
========

.. glossary::

   SEooC
      Safety Element out of Context: an independently developed safety element
      supplied with evidence for integration.

   Dependable Element
      Top-level ``rules_score`` target assembling requirements, architecture,
      components, units and safety evidence.

   Component
      Architectural element that groups units and nested components and owns
      its component requirements and tests.

   Unit
      Smallest architectural element; links one design to its implementation
      targets and tests.

   Assumed System Requirement
      Requirement the surrounding system or context places on the SEooC
      (``AssumedSystemReq``).

   Feature Requirement
      Refinement of assumed system requirements that spans several components
      (``FeatReq``).

   Component Requirement
      Requirement implementable and testable inside one component (``CompReq``).

   AoU
      Assumption of Use: a condition an integrator must satisfy. An AoU received
      from a dependency is handled locally or forwarded to the next integration
      level.

   ASIL
      Automotive Safety Integrity Level. A requirement's ``safety`` is ``QM``,
      ``B`` or ``D``.

   Integrity Level
      Level of a ``dependable_element``: ``QM``, ``A``, ``B``, ``C`` or ``D``
      (``D`` highest, ``QM`` lowest). An element must not depend on one with a
      lower level.

   Maturity
      ``dependable_element`` attribute, ``release`` (default) or
      ``development``. ``development`` turns selected failures into warnings.

   Certified Scope
      Set of Bazel targets declared as part of the certified implementation
      through ``implementation``, ``additional_scope_targets`` and
      ``additional_scope_packages``.

   Public API
      Interfaces the SEooC offers to its users, modelled in a class diagram.

   Internal API
      Interfaces between the units of the SEooC, modelled in a class diagram.

   Dependability Analysis
      Collection of safety analyses of one element: FMEA and fault trees
      (security analysis and DFA are not yet available).

   FMEA
      Failure Mode and Effects Analysis: lists the failure modes of each public
      API method.

   Failure Mode
      Potential failure of an interface, classified by HAZOP guide words
      (``FailureMode``).

   Guideword
      HAZOP keyword such as ``LossOfFunction`` or ``TooLate`` that classifies a
      failure mode.

   FTA
      Fault Tree Analysis: PlantUML diagram that breaks a failure mode down to
      root causes.

   Root Cause
      Leaf of a fault tree, generated from the ``$RootCause(...)`` macro.

   Root Cause Assessment
      Argues that the root causes of a fault tree are handled by AoUs
      (preventive) or component requirements (control), or do not apply.

   TRLC
      Treat Requirements Like Code: text format and tool for requirements.

   LOBSTER
      Tool that traces requirements, design and tests and reports gaps.

   Lock File
      ``test_case_coverage.lock.yaml``: committed record of the test cases
      that cover each requirement.
