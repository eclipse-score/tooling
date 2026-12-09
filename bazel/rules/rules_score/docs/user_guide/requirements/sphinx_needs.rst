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

Requirements from Sphinx-Needs
==============================

Already keep requirements in Sphinx-Needs? The ``*_spn`` rules convert
``stkh_req``, ``feat_req`` and ``comp_req`` needs into the same requirement
providers that ``dependable_element`` and ``component`` consume.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Existing Sphinx-Needs requirements need no rewrite to take part in the
      traceability chain.

   .. grid-item-card:: :octicon:`tools;1em` How

      Point a ``*_spn`` rule at the ``needs.json`` of the repository and name
      the feature or component it converts.

   .. grid-item-card:: :octicon:`verified;1em` Result

      The same requirement providers that TRLC requirements yield, consumed by
      ``dependable_element`` and ``component``.

.. code-block:: starlark

   assumed_system_requirements_spn(
       name = "asr",
       needs = ["//docs:needs_json"],  # tailored stkh_req of this repo
   )

   feature_requirements_spn(
       name = "features",
       feat_id = "feat__my_feature",
       needs = ["//docs:needs_json"],
       deps = [":asr"],
   )

   component_requirements_spn(
       name = "comp_reqs",
       comp_id = "comp__my_component",
       needs = ["//my/component:needs_json"],
   )

Inputs
------

Give each rule at least one source:

- ``needs`` — ``needs.json`` files or tree artifacts (score_docs_as_code exports
  ``//pkg:needs_json``);
- ``docs_bundles`` — public ``docs()`` / ``docs_bundle`` targets (not the private
  ``.__internal__.needs_local`` target);
- ``sphinx_modules`` — the ``_needs`` targets of a ``sphinx_module``.

``feat_id`` and ``comp_id`` select needs by ``satisfied_by``; an empty selection
fails. Link feature requirements to the assumed-system targets via ``deps``. Use
``image_srcs`` for referenced diagrams and ``source_root`` when the Sphinx source
directory is not ``docs``.

Every converted ``stkh_req`` becomes an assumed-system requirement the element
must cover; pass only requirements tailored to the repository. Imported external
needs (``is_external``) are skipped.

Conversion rules
----------------

Defined in ``lobster/config/lobster_sphinx_needs.yaml``:

- The need ``id`` and ``version`` form the LOBSTER tag ``req <id>@<version>``;
  ``content`` becomes the text.
- ``derived_from`` of ``feat_req`` / ``comp_req`` becomes a trace:
  ``id[version==N]`` maps to ``id@N``; any other link filter fails the build.
- ``covers`` is not traced. Needs with ``status: invalid`` are skipped.
- The generated RST page lists id, title, content, version and safety of the
  needs. Title and content are the unchanged RST source.

.. warning::

   Sphinx-Needs validates these needs, not TRLC: there is no TRLC verification,
   ASIL coverage or version-pin check for them. The ``*_spn`` targets do not
   provide ``TrlcProviderInfo``, cannot be TRLC ``deps`` or ``safety_measures``,
   and cannot cross-reference TRLC records. Assumptions of use remain TRLC.
