<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# rules_score Agent Guidance

Developer notes for the `rules_score` Bazel rules; they refine the [root AGENTS.md](../../../AGENTS.md).
Architecture map: [docs/development/tooling_architecture.rst](docs/development/tooling_architecture.rst).

## Layout

- `private/*.bzl`: rule implementations. `providers.bzl`: provider contracts between rules.
  `private/de_*.bzl` are the parts of the `dependable_element` index rule (hierarchy walk, doc
  staging and pages, architecture, AoUs, evidence); `dependable_element.bzl` keeps the macro, attrs
  and verdict wiring.
  `rules_score.bzl` aggregates the public rules and providers; `sphinx_toolchain.bzl` exposes the
  documentation toolchain.
- `src/`: Python helpers run by actions (tests live in `src/tests/<tool>_test.py`; the
  `src/test_case_coverage/` package keeps its tests next to its sources).
  `templates/`: Sphinx/RST templates. `lobster/config/`: LOBSTER configs. `trlc/config/`: metamodel
  (`.rsl`) and tool qualification records (`tools.trlc`).
- `README.md` points to the generated API; `docs/` holds the user guide, architecture and qualification.

## Changing a Rule

- New or changed rule/attr: implement in `private/`, re-export in `rules_score.bzl`, add the
  provider to `providers.bzl` if data flows to other rules, and update the public docstrings.
  The generated API is the attribute reference.
- Tests: layered by level, see [docs/development/test_strategy.rst](docs/development/test_strategy.rst). TL2 analysis
  tests are in `test/analysis/<rule>/`; `test/BUILD` holds the legacy fixtures,
  `lobster_ci_report` and manual-analysis checks. Reuse the helpers in `test/lib`
  (`analysis.bzl` for TL2, `artifacts.bzl` for TL3)
  and fixtures in `test/lib/fixtures` and `test/lib/tl3`. New tests go into the level directories (`test/analysis/`,
  `test/artifacts/`, `private/tests/`, `integration_test/`).
- User-visible change: also update `docs/`, the matching example under `examples/`, and the
  `score-*` skill in `.github/skills`.
- New or changed tool: update `docs/development/tooling_architecture.rst`, `trlc/config/tools.trlc` and the
  qualification records in `docs/requirements/`.
- Python deps: edit `requirements.in`, then regenerate (see the comment in `BUILD`).

## Verify

`test/` and `examples/*` are separate modules and use `score_tooling` via `local_path_override`:

```bash
cd bazel/rules/rules_score/test && bazel test //...
cd bazel/rules/rules_score/integration_test && bazel test //...
TL4_CACHE_DIR=/path/to/cache bazel test //:seooc_example_test --test_output=streamed
cd bazel/rules/rules_score/examples/<name> && bazel build //... && bazel test //...
bazel test -- //bazel/rules/rules_score/... -//bazel/rules/rules_score/examples/...   # from repo root
```

For TL4 timing or cache reuse, set `TL4_CACHE_DIR` to a writable directory; the runner uses its `repo/`
and `disk/` subdirectories and leaves them intact between runs. `TL4_REPOSITORY_CACHE` replaces `repo/`
with an existing repository cache. The caches save downloads and
actions; each nested Bazel still re-evaluates module extensions (about 5 min on 4 cores).
`integration_test/.bazelrc` runs 2 TL4 tests at a time (about 5 GB each); raise
`--local_test_jobs` on larger machines.

Run the narrow target first, and the examples when a rule's behavior or attrs change.
Add `--config=info` or `--config=debug` (root `.bazelrc`) for verbose rule output.
