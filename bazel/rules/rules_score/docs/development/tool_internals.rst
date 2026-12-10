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

Tool Internals
==============

How the checks behind :doc:`../reference/tools/scope_check` and
:doc:`../reference/tools/test_case_coverage` are implemented.

Scope check
-----------

.. code-block:: text

   bazel/rules/rules_score/private/
   ├── cc_dependency_aspect.bzl   # CcDependencyInfo: transitive labels reached from a cc target
   ├── unit.bzl                   # CertifiedScope: scope attr + implementation targets
   ├── component.bzl              # aggregates CertifiedScope + dependent_labels from children
   ├── certified_scope.bzl        # scope index and violation collection (Starlark)
   ├── de_checks.bzl              # scope, integrity and maturity findings of a dependable element
   ├── de_evidence.bzl            # aggregates scopes; writes structural_findings.txt that the verdict test reports
   └── dependable_element.bzl     # wires the evidence into the index rule and the verdict test

The ``CertifiedScope``, ``UnitInfo.dependent_labels`` and
``ComponentInfo.dependent_labels`` providers in
``//bazel/rules/rules_score:providers.bzl`` carry the data flow.

Test case coverage
------------------

Modules
~~~~~~~

.. code-block:: text

   bazel/rules/rules_score/src/test_case_coverage/
   ├── read_gtest_lobster.py       # reads gtest.lobster; also resolve_path, scan, req_ids
   ├── parse_test_spec.py          # test_specification rule: validates RST, writes JSON
   ├── test_spec.py                # loads test_specification JSON by label
   ├── compute_lock.py             # uid/spec serialisation + YAML lock
   ├── check_lock.py               # committed vs computed comparison
   ├── lobster_generator.py        # emits LOBSTER activity artifact
   ├── update_runner.py            # entry point: bazel run <component>.update
   └── test_runner.py              # entry point: bazel test //...

Data flow
~~~~~~~~~

.. code-block:: text

   Requirements targets (.lobster) ──► extract requirement IDs
   subrule_lobster_gtest ───────────► gtest.lobster (unit tests, component tests)
   test_specification (RST) ─► parse_test_spec ─► <name>.test_spec.json
                                              │                 │
                                    read_gtest_lobster      test_spec
                                    (uid, req refs, GWT,    (spec by label,
                                     test-spec label)        via manifest)
                                              │                 │
                                        compute_lock ◄──────────┘
                                    ┌─────────┴──────────────┐
                              RUN phase                TEST phase
                          (bazel run .update)       (bazel test)
                                    │                    │
                             rewrite lock         compare uid+spec
                             file in WS           vs committed lock
                                                         │
                                               lobster_generator
                                               (ok / fail per test)

Test specification lookup
~~~~~~~~~~~~~~~~~~~~~~~~~

``test_specification`` targets run ``parse_test_spec`` as the build action
``TestSpecificationCheck``. The action writes ``<name>.test_spec.json`` with the
parsed content and the labels of the target and of its RST file, relative to
their own repository (``//pkg:name``, ``//pkg:name.rst``).

A test case references a spec as text in a ``RecordProperty``, so Bazel's
repository mapping does not apply to it. Instead, the ``unit`` macro records how
each ``test_specs`` entry is spelled in the unit's repository (``:name`` in
``//pkg`` becomes ``//pkg:name``, ``@spec_repo//specs:name`` is kept) and resolves
the label itself as usual. ``unit`` and ``component`` pass these pairs to both
runners in a manifest (``TEST_CASE_COVERAGE_SPEC_MANIFEST``), one
``<json path><TAB><reference>`` per line.

For each test case with a ``test-spec`` property the runners normalize the
reference (``@@//pkg:name``, ``@//pkg:name`` and ``//pkg/name`` become
``//pkg:name``) and look it up:

#. among the references from the ``test_specs`` entries;
#. otherwise among the repository-relative labels of the JSON files.

A key that two different specifications claim is ambiguous and does not resolve.
None of this depends on canonical repository names.
