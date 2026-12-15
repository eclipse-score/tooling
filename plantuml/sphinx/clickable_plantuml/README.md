<!-- ----------------------------------------------------------------------------
  Copyright (c) 2026 Contributors to the Eclipse Foundation

  See the NOTICE file(s) distributed with this work for additional
  information regarding copyright ownership.

  This program and the accompanying materials are made available under the
  terms of the Apache License Version 2.0 which is available at
  https://www.apache.org/licenses/LICENSE-2.0

  SPDX-License-Identifier: Apache-2.0
----------------------------------------------------------------------------- -->

# clickable_plantuml

Sphinx extension that makes PlantUML diagrams clickable.

## Concept: draw first, link later

A diagram is drawn where its sources are, and linked where its URLs are known.

| Stage | Knows | Produces |
|---|---|---|
| `architectural_design`, `unit_design`, `safety_analysis` | the `.puml` and its includes | `x.puml.score.svg`, no links |
| `dependable_element` | which diagram refines which | `diagram_links.json` |
| `clickable_plantuml` | the page of each diagram | the linked SVG |

```{uml} docs/assets/clickable_plantuml_pipeline.puml
:align: center
:alt: clickable_plantuml pipeline overview
```

So changing a link or a page draws nothing again.

The extension neither parses PlantUML nor decides which diagram links where: it reads the
`diagram_links.json` files the Architecture Verifier writes (see *Link Rules*).

### How a link finds its place

PlantUML tags what it draws with its origin. A call `App -> sl : Get()` on the sixth line below
`@startuml` becomes

```xml
<g class="message" data-source-line="6"> ... <text>Get()</text> </g>
```

and the entry `{"line": 7, "method": "Get", "targets": ["get_detail.puml"]}` of a diagram
starting with `@startuml` puts an `<a>` around that text. Elements are found by
`data-qualified-name`, `arch-ref` fragments by a marker drawn into them.

These attributes are no documented interface of PlantUML:
`rules_score/src/tests/plantuml_svg_contract_test.py` gates every upgrade.

### A link is missing

| Warning | Cause | Fix |
|---|---|---|
| `no link for element x` | no element, or several, named `x` | give the element a unique alias |
| `no link for call m on line n` | no message, or two, on that line name `m`, or it holds a link | check `!include`d messages on the same line |
| `no link for arch-ref on line n` | no `arch-ref` box starts on that line | rebuild the links |
| none | the target diagram is on no page | add it to the docs |

The warnings are of type `clickable_plantuml.link`.

### Diagrams Sphinx draws itself

Inline `.. uml::`, requirement images, diagrams using `<img>`, `%date` or remote includes, output
formats other than `svg_obj` and a replaced `plantuml` command use no prerendered SVG.
`sphinxcontrib-plantuml` draws them, and the links go into their source. A rejected diagram at
`development` maturity embeds PlantUML's error SVG; its finding is collected through Bazel's
`sarif` output group.

## How It Works

1. **Link loading** (`builder-inited`) – Loads every `diagram_links.json` in
   the Sphinx source directory in sorted path order. Nested dependable
   elements stage their own file; when two files link the same alias or call,
   the first wins. A file with an unknown `version` is skipped with a
   warning.

2. **Diagram location mapping** (`doctree-read`) – Records which `docname`
  contains which `.puml` diagram, keyed by the canonical workspace-relative
  path.  A node's identity is recovered by normalising its absolute path
  (`srcdir` + the node's `incdir` + `filename`) and deriving exactly one
  canonical key using the precomputed workspace offset from `builder-inited`.
  Matching is exact canonical-key equality after an `os.path.realpath` prefix
  strip; a safe *unique*-suffix fallback additionally covers symlinked/staged
  layouts where the prefix strip doesn't line up (only used when exactly one
  known source key matches — never a best-effort guess among several
  same-basename candidates), so same-basename diagrams in different packages
  remain distinct.
  A diagram of another repository has the key `../<repo>/<path>` but is staged
  at `_repos/<module>/<path>` below its view, whatever its real location; the
  suffix match compares the node's staged path with that location (`<module>`
  is the repository name without its version suffix).

3. **Element links** (`doctree-resolved`) – Each element link of the diagram
   whose target diagram is part of the docs links the element its alias names.
   URLs are percent-encoded. In `svg_obj` mode they are relative to `_images/`,
   else to the page.

   * **Drawn SVG:** the one element whose qualified name is the alias, or ends
     in `.<alias>`.
   * **Source:** `url of <alias> is [[url]]`. An alias that is not a plain
     identifier is written quoted (`url of "a::b" is [[url]]`); one that
     contains a double quote or a line break cannot be written and is reported
     with a warning.

4. **Call links** (`doctree-resolved`) – The label of a refined call
   (`A -> B : Get()`) on the linked line is linked; the arrow and the lifeline
   stay unlinked. The link goes to the first target that is part of the docs;
   with several targets the tooltip names all. No link is written when the
   label already holds a link or when the label on that line does not name the
   call's method (a stale `diagram_links.json`).
  Qualified and template calls such as `Box<T>::Get<U>(x)` match the bare
  method `Get`; the complete original label is retained as link text.

5. **Page-local links** (`doctree-resolved`) – A `[[#anchor ...]]` link in any
   diagram points at the anchor of the page that holds the diagram, so it works
   when the diagram is embedded as an image (`svg_obj`), where a bare `#anchor`
   would resolve against the image. Links of other forms are not changed.

6. **Drawn diagrams** – Where `x.puml.score.svg` stands beside `x.puml`, the
   `plantuml` node is replaced by one holding the linked SVG, written to
   `_images/score-<hash of its content>.svg`. A changed SVG re-reads its pages.

7. **Incremental / parallel support** – `env-purge-doc` removes stale entries
   when a document is re-read; `env-merge-info` merges state from parallel
   worker processes. The `clickable_plantuml_links_digest` config value
   (`config-inited`) holds a digest of all `diagram_links.json` files; Sphinx
   re-reads all documents when it changes, so changed links never stay stale
   in unchanged pages.

## Link Rules

The rules are implemented and unit-tested in `validation/core/src/links/`;
the call links follow the sequence refinement rule of
`docs/specifications/sequence_refinement.md`.

- **Defines and references** – A component diagram element is a *define* when
  it has children or the `@startuml` name is its alias or name. A class
  diagram entity is a define when it has members or the `@startuml` name is
  its name or last id segment; a namespace holding a define is a define too
  (a *namespace define*). All other elements, all relation endpoints and all
  sequence participants are *references*.
- **Element links** – A reference links to the one other diagram that
  defines its exact id. If only the source diagram defines that exact id,
  there is no link or fallback. If no diagram defines the exact id, the
  complete reference id must match a suffix at an id-segment boundary
  (`unit_1` matches `pkg.comp.unit_1`,
  but `other.unit_1` does not). Qualified references never fall back to bare
  names: `pkg.comp.unit_1` does not match `unit_1`. No matching candidate means
  no link or ambiguity warning. Namespace
  defines lose against diagrams that draw the element; remaining ties go to
  the closest path, then to the diagram with most entries below its matching
  full definition ids, counting each entry once. A
  tie after that gives no link and a warning. The first reference per alias
  that has a definer is linked.
- **Call links** – A call links to the sequence diagrams that refine it, in
  any architectural design of the dependable element. Only refinements that
  pass the refinement check are linked: synchronous windows must be closed,
  asynchronous same-level windows must have end markers, and zoom details
  must keep the boundary and exits. Automatic same-level matching may link
  unrelated scenarios with identical calls. A call without such a refinement
  gets no link. Calls written in an `!include` fragment get no link.
- **Reference links** – A `ref over ... : arch-ref <name>` box links to the
  diagram named `<name>` if it passes the refinement check (`ref_links`).
  The box text is linked, also where it stands on its own
  line below `ref over ...`. Boxes written in an
  `!include` fragment get no link.
- **Window-end markers** – A one-line `ref over ... : score-window-end` box is
  removed from every PlantUML diagram of the HTML build, with or without links.

### Warning: suffix matching can create incorrect links

> **Suffix matching does not verify the omitted namespace prefix. A single
> candidate can produce an incorrect link without an ambiguity warning.**

If no exact definition exists, `impl.HandleType` can link to
`other.impl.HandleType`, even if the intended id is `score.impl.HandleType`.
All reference segments must match; existing namespace qualifiers are never
discarded. For example, `billing.Dispatcher` cannot link to a bare `Dispatcher`
or to `logging.Dispatcher`.

A bare reference such as `Dispatcher` can still match a qualified definition
such as `logging.Dispatcher`. Diagram file paths are only tie-breakers, not
proof of namespace identity; an unresolved final tie gives no link, but an
incorrect candidate need not tie.

**Use the same fully qualified ids in references and definitions when
namespace identity matters.** Review fallback-generated links; matching
display names or nearby file paths do not establish element identity.
The current implementation enables suffix matching automatically; there is
no exact-match-only configuration.

### Concrete example

```text
' overview.puml — top-level leaves are REFERENCES
@startuml
[Gateway] --> [Proxy]
@enduml
```

```text
' proxy_detail.puml — Proxy has a child → DEFINE
@startuml
package Proxy { [RequestHandler] }
@enduml
```

Result: `Proxy` in `overview.puml` links to `proxy_detail.puml`.
`Gateway` has no definer → no link.

## `diagram_links.json` Format

Written by `validation_cli --links-output`, read by this extension. Paths are
workspace-relative diagram sources; links are sorted.

```json
{
  "version": 1,
  "element_links": [
    { "source": "pkg/overview.puml", "alias": "Proxy", "target": "pkg/proxy_detail.puml" }
  ],
  "call_links": [
    { "source": "pkg/overview.puml", "line": 19, "method": "Get",
      "targets": ["pkg/get_detail.puml"] }
  ],
  "ref_links": [
    { "source": "pkg/overview.puml", "line": 23, "target": "pkg/set_detail.puml" }
  ]
}
```

`line` is the 1-based line of the call (or of the `ref over` box) in `source`;
`method` is the call label up to the first `(`. `ref_links` is optional; the
file `version` stays 1.

## End-to-End Examples

The scenarios are built and regression-tested by `rules_score`'s own test
suite in
[`bazel/rules/rules_score/test/BUILD`](https://github.com/eclipse-score/tooling/blob/main/bazel/rules/rules_score/test/BUILD).
Each `*_link_json_test` runs
[`check_diagram_link.sh`](https://github.com/eclipse-score/tooling/blob/main/bazel/rules/rules_score/test/check_diagram_link.sh)
to assert one element link in the Bazel-built `diagram_links.json`:

- **Component diagrams** — `overview.puml` references `Proxy`,
  `proxy_detail.puml` defines it (`clickable_example_link_json_test`).
- **Cross-diagram-type interface** — the component diagram
  `interface_overview.puml` references `InternalInterface`, the class diagram
  `interface_detail.puml` defines it
  (`interface_example_link_json_test`).
- **Class diagrams** — `class_overview.puml` references `AuditTrail`,
  `class_detail.puml` defines it (`class_example_link_json_test`).
- **Static architecture to public API** — `public_api_overview.puml`
  references `PublicInterface`, defined in `public_api_detail.puml`
  (`public_api_example_link_json_test`).
- **Unit to its class diagram** — `unit_overview.puml` references
  `unit_one`, `unit_class_detail.puml` defines it
  (`unit_example_link_json_test`); variants match by namespace
  (`namespace_unit_example_link_json_test`) and by fully qualified unit namespace
  (`leaf_unit_example_link_json_test`).
- **Dynamic architecture** — participants of `dynamic_overview.puml` and units
  of `dynamic_component_detail.puml` link to their class diagrams, and
  `TaskInterface` to the public API (`dynamic_*_link_json_test`).
- **Call links** — `diagram_links_golden_test` pins the `diagram_links.json`
  of a dependable element whose zoom levels span two architectural designs:
  an element link, a call link, a call with two details and a call in an
  `!include` fragment (no link). `diagram_links_validation_test` asserts that
  its diagrams have no zoom findings, so every call link is validated.

```shell
bazel test //bazel/rules/rules_score/test:clickable_example_link_json_test
```
