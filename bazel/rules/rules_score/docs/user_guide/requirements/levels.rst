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

Writing the Levels
==================

Each level is one set of TRLC files and one Bazel target. The tabs show the
record and its target. For the concept see :doc:`../requirements`; for the
wording of a requirement see :doc:`writing`.

Assumed system requirements
---------------------------

System-level requirements that your SEooC receives from its context, for example
from a system specification.

.. tab-set::
   :sync-group: source

   .. tab-item:: TRLC
      :sync: source

      .. literalinclude:: ../../examples/minimal/requirements/asr.trlc
         :language: trlc
         :start-at: ScoreReq.AssumedSystemReq ASR_001 {
         :end-at: }

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-at: assumed_system_requirements(
         :end-at: )

Feature requirements
--------------------

Derived from one or more assumed system requirements.

.. tab-set::
   :sync-group: source

   .. tab-item:: TRLC
      :sync: source

      .. literalinclude:: ../../examples/minimal/requirements/feature_requirements.trlc
         :language: trlc
         :start-at: ScoreReq.FeatReq FEAT_001 {
         :end-at: }

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-at: feature_requirements(
         :end-at: )

Component requirements
----------------------

Component requirements may name more than one parent, as ``REQ_COMP_004`` does.
The minimal example has one parent per requirement (``COMP_001``).

.. tab-set::
   :sync-group: source

   .. tab-item:: TRLC
      :sync: source

      .. literalinclude:: ../../examples/minimal/requirements/component_requirements.trlc
         :language: trlc
         :start-at: ScoreReq.CompReq COMP_001 {
         :end-at: }

      .. literalinclude:: ../../examples/seooc/docs/requirements/component_requirements.trlc
         :language: trlc
         :start-at: ScoreReq.CompReq REQ_COMP_004 {
         :end-at: }

   .. tab-item:: BUILD
      :sync: build

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-at: component_requirements(
         :end-at: )

Next: :doc:`allocation`.

Rule reference
--------------

- :bzl:obj:`assumed_system_requirements`
- :bzl:obj:`feature_requirements`
- :bzl:obj:`component_requirements`
