<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# LOBSTER RST report

`lobster-rst-report` renders a LOBSTER report as Sphinx RST: one document
with `--out`, or an overview, issues, tracing policy and one page per level
with `--out-dir`.

Two or more instances of a parameterized or typed GoogleTest share a dropdown
when they have the same displayed evidence at the same level. The dropdown
shows their common name (for example, `Prefix/Suite:Test/*`) and instance count.
Instances that differ stay in separate dropdowns, so one family can appear as
several groups, for example one for its OK and one for its MISSING instances.
The issues table groups identical rows. A trace list shows one link per test
family and level; it targets the first instance with issues and states how many
have them. Every instance keeps an anchor: a Sphinx label if a link targets it,
else an HTML id. LOBSTER evidence, coverage, verdicts and the counts in section
headings and badges stay per instance.
