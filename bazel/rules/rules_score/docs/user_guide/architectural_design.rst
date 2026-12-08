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

Architectural Design
=====================

Declared vs. Implemented Architecture
---------------------------------------

- **Declared architecture** — the PlantUML diagrams passed to ``architectural_design`` (``static``, ``dynamic``, ``public_api``, ``internal_api``). This is what your architecture is *supposed* to look like: the components, units, and interfaces you intend to build, and how they should relate to each other.

- **Implemented architecture** — the actual Bazel targets that get compiled and tested: ``unit(implementation = [...])`` wraps the real source files, ``component(components = [...])`` groups those units, and ``dependable_element(components = [...])`` assembles the complete SEooC. This is what your architecture *actually* is.

Because these two views are authored independently, they can drift apart. Therefore ``rules_score`` implements an automatic **architecture consistency** check that runs in ``bazel test //pkg:<dependable_element>``: every component or unit that appears in ``dependable_element.components`` must also appear, under the same name, in the static PlantUML diagram declared via ``architectural_design.static`` — and vice versa. A mismatch fails the test. See :doc:`../getting_started/general` for the full list of automatic validations ``rules_score`` performs.

Overview and Hierarchy
------------------------

Software in ``rules_score`` is structured in three levels:

::

    dependable_element   (SEooC — complete Safety Element out of Context)
    └── component        (groups units; owns component-level integration tests and requirements)
        ├── unit         (smallest independently verifiable architectural element: implementation + unit tests)
        └── component    (components can be nested for deeper hierarchies)
            └── unit

Two rules apply:

- ``unit`` targets must always be wrapped in a ``component``. A ``unit`` listed directly in
  ``dependable_element.components`` (or a ``<<unit>>`` directly under the ``<<SEooC>>``) is an error.
- ``component`` targets can be nested: a component may contain other components as well as units, allowing arbitrary depth.

Below the different levels there are multiple views which present the architecture from different perspectives:

- **Static** — the structural organisation: which components and units exist, how they nest, and how they depend on each other. Validated against the Bazel model by the ``dependable_element`` test.
- **Dynamic** — behavioural sequences, state transitions, and activity flows. Sequence diagrams are validated against the static design and the public/internal API.
- **Public API** — the interfaces the SEooC exposes to its environment, linked to safety analysis via ``FailureMode.interface``.
- **Internal API** — interfaces exposed between components inside the SEooC that are not part of the public boundary.

``bazel test //pkg:<architectural_design>`` checks the views against each other; the ``dependable_element`` build checks the static view against the Bazel model. :doc:`../overview` lists every check with its specification.


Determining Components and Units
--------------------------------

The Bazel rules and the consistency check only verify that your declared and
implemented structure *match* — they cannot tell you whether the structure is
*good*. Deciding what becomes a ``component`` and what becomes a ``unit`` is a
design activity.

Start from the requirements and the public interface, then decompose top-down:
the ``dependable_element`` is fixed by the SEooC boundary (its public API), and
you refine it into components and units until every leaf is small enough to be
implemented and tested by one owner.

What makes a unit
~~~~~~~~~~~~~~~~~~

A **unit** is the smallest architectural element that is *independently
verifiable*. Model something as a unit when it satisfies all of the following:

- **Single responsibility** — it does one thing; you can state its purpose in a
  single sentence without using "and".
- **Independently verifiable** — its behaviour can be fully covered by unit
  tests through a narrow interface, without standing up the rest of the SEooC.
- **Cohesive implementation** — its source files (the ``cc_library`` behind
  ``unit.implementation``) change together and share the same data.
- **One owner** — a single team/person is responsible for its design and tests.
- **Backed by a unit design** — its internal class structure is documented and
  validated against the code via :doc:`unit_design`.

If a unit's class diagram grows several unrelated clusters of classes, or its
unit tests split into groups that never share fixtures, it is really two units.

What makes a component
~~~~~~~~~~~~~~~~~~~~~~~~

A **component** *groups* units (and possibly sub-components) that collaborate to
deliver a coherent piece of feature behaviour. Introduce a component when:

- Several units together realise **one feature** or provide **one internal
  interface** to the rest of the SEooC.
- The grouping owns behaviour that only emerges from unit *interaction* —
  captured by **component-level integration tests** and **component
  requirements** (``CompReq``).
- It gives you a stable boundary you can allocate requirements to and reason
  about in the safety analysis.

Nest a component inside another component only when the inner grouping has its
own meaningful interface and requirements; do not nest purely to mirror source
folders.

Deciding the boundaries
~~~~~~~~~~~~~~~~~~~~~~~~~

Use these heuristics — most are the classic **high-cohesion / low-coupling**
rules applied to the ``rules_score`` element levels:

- **Cohesion first** — put things that change together and share data in the
  same element; split things that change for different reasons.
- **Minimise the interface** — prefer a decomposition that yields the *fewest,
  narrowest* interfaces between elements. A boundary that needs a wide,
  chatty interface is usually in the wrong place.
- **Follow the requirement allocation** — a ``CompReq`` is allocated to exactly
  one component. If a candidate requirement naturally splits across two groups,
  that is a component boundary; if it lands entirely inside one group, keep it
  together.
- **Match the failure-containment goal** — a component/unit boundary is also a
  boundary for the safety analysis. Draw boundaries so that a failure can be
  argued about, and a control measure placed, at a single element (see
  :doc:`dependability_analysis`).
- **Keep units testable in isolation** — if you cannot unit-test a candidate
  unit without a second unit present, either merge them or introduce an
  interface (internal API) so the dependency can be substituted.

Public vs. internal interfaces
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

- An interface is **public API** when it is part of the SEooC's contract with
  its environment — it is bound from the ``<<SEooC>>`` element and feeds
  ``FailureMode.interface`` traceability. Keep the public API as small as the
  requirements allow; every public method is a contract with the user and a safety-analysis
  entry point.
- An interface is **internal API** when it exists only *between* components/units
  inside the SEooC. Model it inside the owning element's namespace. Promote an
  interface from internal to public only when an external requirement forces it.

Common anti-patterns
~~~~~~~~~~~~~~~~~~~~~~

- **Folder-driven decomposition** — creating a component per source directory
  instead of per feature/interface. Structure follows responsibility, not layout.
- **God unit** — one unit that accumulates unrelated responsibilities because it
  was the first one created. Split as soon as a second responsibility appears.
- **Anaemic component** — a component that only forwards calls and owns no
  integration tests or requirements. Either give it a real boundary or flatten it.
- **Leaky public API** — exposing an interface publicly for convenience. It then
  drags in unnecessary failure modes and AoUs.

Rendering: Diagrams, Wrapper Pages, and Directory Navigation
---------------------------------------------------------------

Each view (``static``, ``dynamic``, ``public_api``, ``internal_api``) is just a
flat list of ``.puml`` files, but Sphinx needs an actual page to
put every diagram on, plus a place in the sidebar to reach it from.
``architectural_design`` builds that structure automatically:

- Every diagram gets an auto-generated wrapper page — a ``.rst`` file
  containing a single ``.. uml::`` directive — named after the diagram's own
  file stem (``foo.puml`` → page ``foo``).
- Every directory that contains at least one diagram or authored page gets a
  generated ``index.rst`` with a ``toctree`` listing that directory's pages
  and its subdirectories, mirroring the on-disk layout of the files you passed
  to ``static``/``dynamic``/``public_api``/``internal_api``. Nesting is
  unlimited.
- Directory levels that hold nothing of their own and lead to a single
  subdirectory are skipped, so a diagram at ``foo/bar/baz.puml`` is reached
  through one ``foo/bar/index.rst`` rather than a chain of navigation pages
  that each contain a single link. A view consisting of one page and nothing
  else gets no generated index at all; that page becomes the view's root.
- The view's top-level (root) index is the single toctree entry surfaced on
  the enclosing ``dependable_element`` page for that view.

Authoring pages alongside diagrams
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

A generated wrapper page is only a placeholder; real prose belongs alongside
your ``.puml`` files, passed in the same view attribute. What happens depends
on the file's stem relative to the diagrams already in that directory:

.. list-table::
   :header-rows: 1

   * - You add
     - Effect
     - When to use it
   * - ``<stem>.rst``/``.md`` with no matching ``<stem>.puml`` in the same
       directory
     - **Standalone page** — an ordinary extra entry in that directory's
       toctree.
     - Prose that isn't about one specific diagram — design rationale, an
       overview, background context.
   * - ``<stem>.rst``/``.md`` next to a same-stem ``<stem>.puml``
     - **Override** — replaces that diagram's generated wrapper page
       outright. The ``.puml`` is still staged as a sibling, so your page can
       embed it with its own ``.. uml:: <stem>.puml``.
     - You want narrative directly around one specific diagram instead of it
       rendering bare.
   * - ``index.rst``/``index.md``
     - **Compose** — your content is rendered *above* the generated
       directory-level toctree, which is otherwise left untouched (every
       diagram in that directory keeps its navigation entry). Your title
       becomes the index page's title.
     - A directory-level introduction that must not hide any diagram from
       the navigation.

A ``.puml`` file whose own stem is literally ``index`` is
rejected at analysis time — that stem is reserved for the directory's
generated navigation page; name the diagram something else.

Two files that would stage at the same relative path (for example both a
``.rst`` and a ``.md`` for the same stem) also fail the build, with a message
naming both conflicting sources, instead of surfacing a raw Bazel
action-conflict error.

See ``examples/seooc/design`` for a working demonstration: ``index.md``
composes an introduction above the static view's root navigation, and
``public_api.rst`` overrides the generated wrapper for ``public_api.puml``.

Static Architecture
--------------------

The static view describes the **structural organisation** of your software: what components and units exist, how they relate to each other, and which dependencies they carry. It is the primary input for the architecture consistency check.

PlantUML
~~~~~~~~~

Write a PlantUML class or component diagram that names every ``component`` and ``unit`` from your Bazel BUILD file.

.. uml:: ../_assets/SeoocExample_StaticDesign.puml
   :align: center
   :alt: SEooC example static architecture

.. literalinclude:: ../_assets/SeoocExample_StaticDesign.puml
   :language: text
   :lines: 14-

Valid PlantUML Definitions
^^^^^^^^^^^^^^^^^^^^^^^^^^^

The validator identifies elements by their **stereotype**, not by the PlantUML keyword used. Both ``package`` and ``component`` keywords are accepted at each level.

.. list-table::
   :header-rows: 1

   * - Stereotype
     - Valid PlantUML keywords
     - Meaning
     - Bazel rule
   * - ``<<SEooC>>``
     - ``package``, ``component``
     - Safety Element out of Context boundary
     - ``dependable_element``
   * - ``<<component>>``
     - ``component``, ``package``
     - Architectural component
     - ``component``
   * - ``<<unit>>``
     - ``component``, ``package``
     - Leaf implementation unit
     - ``unit``

Interface Bindings
^^^^^^^^^^^^^^^^^^^

Any component-type element (``<<SEooC>>``, ``<<component>>``, or ``<<unit>>``) can bind directly to an interface using the lollipop syntax — also a dedicated port can be drawn.

.. code-block:: text

    @startuml static_design

    package safety_software_seooc_example <<SEooC>> {
        component component_example <<component>> {
            component unit_1 <<unit>>
            component unit_2 <<unit>>
            component sub_component_example <<component>>

            interface InternalInterface
            unit_1 -l-( InternalInterface
            unit_2 -r- InternalInterface
        }
    }

    interface SampleLibraryAPI

    safety_software_seooc_example -d- SampleLibraryAPI

    @enduml

Named Ports (alternative)
^^^^^^^^^^^^^^^^^^^^^^^^^^

When an element needs an explicitly named, standalone binding point — for example to distinguish multiple provided interfaces without attaching them to a specific child unit — declare a ``portin`` / ``portout`` inside the ``<<SEooC>>`` or ``<<component>>`` element instead of binding directly on a child element:

.. code-block:: text

    @startuml SeoocExample_StaticDesign

    package safety_software_seooc_example <<SEooC>> {
        component component_example <<component>> {
            component unit_1 <<unit>>
        }

        portin  p_required   ' required interface port
        portout p_public     ' provided interface port
    }

    interface RequiredInterface
    interface SampleLibraryAPI

    p_required -( RequiredInterface : requires
    p_public   - SampleLibraryAPI : provides

    @enduml

.. _overview-and-detail-diagrams:

Splitting Into an Overview and Detail Diagrams
^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

For a large architecture, pass more than one file to ``static``: one shared
**overview** diagram that bare-declares the SEooC boundary and its top-level
components, plus one or more **detail** diagrams that elaborate a component's
internals. All files passed to ``static`` are resolved *together*: a
top-level element with a body in a detail file that matches a nested
declaration in the overview file (same name, element type and stereotype) is
implicitly anchored onto it, so the detail file needs no wrapper and no
repeated interfaces/relations:

.. code-block:: text

    ' overview_design.puml
    @startuml overview_design

    package safety_software_seooc_example <<SEooC>> {
        component component_example <<component>>
    }

    interface SampleLibraryAPI
    safety_software_seooc_example -d- SampleLibraryAPI

    @enduml

.. code-block:: text

    ' static_design.puml
    @startuml static_design

    component component_example <<component>> {
        component unit_1 <<unit>>
        component unit_2 <<unit>>
    }

    @enduml

.. code-block:: starlark

    architectural_design(
        name   = "my_arch",
        static = ["overview_design.puml", "static_design.puml"],
    )

See ``examples/seooc/design`` for the full working pair.

**Limitations:**

- Exactly one file must be the "home" for a given parent's full set of
  children — one diagram declares *all* of a parent's children; the others
  may declare the parent without children or with a subset of them. Two
  files each declaring a different, incomplete subset of the same parent's
  children, with no file holding all of them, is rejected as a merge error.
  Interfaces are exempt.
- Anchoring only fires for a top-level element with a body that matches
  exactly one other file's nested declaration (same name, element type, and
  stereotype); a bodyless re-declaration stays a separate top-level entity,
  and a match under more than one distinct parent across the file set is an
  ambiguity error rather than a guess.
- A relation's *source* must be declared (or anchored) in the file that
  writes it; only its *target* may resolve to another file in the same
  ``static`` group.

See :ref:`multiple-static-puml-files` for the complete merge rules.

The same split works in every other view. Each view is resolved on its own, so
ids are never shared between ``static``, ``dynamic``, ``public_api`` and
``internal_api``:

- **Class diagrams** (``public_api``, ``internal_api``): an overview nests a
  class without a body, a detail file declares it with its members; the detail
  file is anchored the same way as for components. Write the ``class`` keyword
  in every file, otherwise a file may be detected as a component diagram.
- **Sequence diagrams** (``dynamic``): one file declares the participants
  (the cast), the scenario files use only the aliases and an ``activate`` so
  they are detected as sequence diagrams.
- **Activity diagrams** have no names to share.

.. code-block:: text

    ' cast.puml
    @startuml
    participant "logging::Recorder::Backend" as Backend
    @enduml

    ' scenario.puml
    @startuml
    Client -> Backend : Write()
    activate Backend
    @enduml

See :ref:`multiple-files-other-views` for the rules and error messages.

Bazel
~~~~~~

architectural_design
^^^^^^^^^^^^^^^^^^^^^

.. code-block:: starlark

    load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "architectural_design")

    architectural_design(
        name   = "my_arch",
        static = ["static_design.puml"],  # the static diagram above
        dynamic = ["sequence_design.puml"],
    )

``static`` accepts more than one ``.puml`` file — see
:ref:`overview-and-detail-diagrams` above for splitting a large architecture
into an overview plus detail diagrams, and their limitations.

unit
^^^^^

.. code-block:: starlark

    load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "unit")

    # Unit 1
    cc_library(name = "unit_1_lib",  srcs = ["foo.cpp"],      hdrs = ["foo.h"])
    cc_test   (name = "unit_1_test", srcs = ["foo_test.cpp"], deps = [":unit_1_lib"])

    unit(
        name           = "unit_1",
        unit_design    = ["//unit_1/docs:unit_design"],
        implementation = [":unit_1_lib"],
        tests          = [":unit_1_test"],
    )

    # Unit 2
    cc_library(name = "unit_2_lib",  srcs = ["bar.cpp"],      hdrs = ["bar.h"])
    cc_test   (name = "unit_2_test", srcs = ["bar_test.cpp"], deps = [":unit_2_lib"])

    unit(
        name           = "unit_2",
        unit_design    = ["//unit_2/docs:unit_design"],
        implementation = [":unit_2_lib"],
        tests          = [":unit_2_test"],
    )

component
^^^^^^^^^^

.. code-block:: starlark

    load("@score_tooling//bazel/rules/rules_score:rules_score.bzl",
         "component", "component_requirements")

    component_requirements(
        name = "component_requirements",
        srcs = ["component_requirements.trlc"],
        deps = [":feature_requirements"],
    )

    # The component maps to ComponentExample in the PlantUML diagram
    component(
        name         = "component_example",
        requirements = [":component_requirements"],
        components   = [":unit_1", ":unit_2"],
        tests        = [],
    )

Decoupling the Bazel Target Name from the Diagram Alias
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

By default the consistency check matches a ``unit``/``component`` against the
PlantUML diagram by its Bazel target name. Pass ``design_name`` to match
against a different alias instead — useful when the Bazel target name must
follow a repo-wide naming convention that differs from the architecture diagram:

.. code-block:: starlark

    unit(
        name           = "unit_1_impl",
        design_name    = "unit_1",  # matches "unit_1" in the PlantUML diagram
        unit_design    = ["//unit_1/docs:unit_design"],
        implementation = [":unit_1_lib"],
        tests          = [":unit_1_test"],
    )

Dynamic Architecture
----------------------

The dynamic view describes **behavioural aspects** — sequences of interactions, state transitions, and activity flows. Dynamic diagrams document how your software behaves at runtime. Sequence diagrams are validated against the static design and the public/internal API (see :doc:`../overview`).

PlantUML
~~~~~~~~~

.. uml:: ../_assets/SeoocExample_DynamicDesign.puml
   :align: center
   :alt: SEooC example dynamic sequence

.. literalinclude:: ../_assets/SeoocExample_DynamicDesign.puml
   :language: text
   :lines: 14-

Bazel
~~~~~~

.. code-block:: starlark

    architectural_design(
        name    = "my_arch",
        static  = ["static_design.puml"],
        dynamic = ["sequence.puml"],
    )

Callbacks to an Actor
~~~~~~~~~~~~~~~~~~~~~~

Model a callable that an actor hands to the SEooC as an interface stereotyped ``<<callback>>`` in
the ``public_api`` diagram. Its public ``operator()`` defines the argument count. Public API
methods take it as a parameter:

.. code-block:: text

    ' public_api.puml
    interface MessageCallback <<callback>> {
        +operator()(connection: Connection, message: Message): void
    }
    interface IServer <<interface>> {
        +StartListening(sent_callback: MessageCallback): void
    }

Use ``<<callback>>`` only on interfaces. Each needs exactly one public ``operator()`` and must be
the parameter type of at least one public API method; otherwise validation fails. A parameter type
that matches several callback interfaces (``Callback`` with ``a::Callback`` and ``b::Callback``) is
an error: qualify the type. A value passed to an operation without a callback-typed parameter at
that position is not a registration.

In the sequence diagram the actor registers a value by name and the SEooC later calls it back by
that name. The callback must go to the actor that registered it, its type must be a required
interface of the calling element, and the argument count must match ``operator()``. A registered
name is always checked this way, even if it equals an interface or method name. ``&x``,
``std::move(x)`` and ``std::forward<T>(x)`` register ``x``:

.. code-block:: text

    ' sequence.puml
    actor App
    participant server <<unit>>

    App -> server : StartListening(sent_callback)
    server ->> App : sent_callback(connection, message)

Labelling the callback with the interface name or one of its methods stays valid. Use ``(...)`` to
leave the arguments unspecified. See :doc:`../reference/tools/specs/sequence_public_api` for how
registrations merge across ``alt``, ``opt``, ``loop``, ``break`` and ``par``; registrations do not
cross sequence diagrams.

Zoom into a Black Box
~~~~~~~~~~~~~~~~~~~~~~

A call to a SEooC, component or unit can be zoomed: a second sequence diagram repeats the call one
level deeper and shows the inside. There is no marker. The build links the two diagrams because
the first call of the deeper diagram has the same sender, the same method and a receiver that is a
direct child of the receiver above. The deeper diagram can be in any ``architectural_design`` of
the same ``dependable_element``, which checks the zoom rules below.

The nesting comes from the static design:

.. code-block:: text

    package safety_software_seooc_example <<SEooC>> {         ' level 0
        component component_example <<component>> {           ' level 1: child of the SEooC
            component unit_1 <<unit>>                         ' level 2: child of component_example
        }
    }

Three diagrams show the same call at three levels. The parts that have to match are the sender
(``App``), the method (``GetNumber``) and the receiver one level deeper:

.. code-block:: text

    ' get_number_seooc.puml          (level 0)
    App -> safety_software_seooc_example : GetNumber()
    safety_software_seooc_example -> Platform : Log()
    safety_software_seooc_example --> App : number

    ' get_number_component.puml      (level 1)
    App -> component_example : GetNumber()      ' same sender, same method, child of level 0
    component_example -> unit_1 : GetNumber()   ' new: the component hands the work to unit_1
    unit_1 --> component_example : number
    component_example -> Platform : Log()       ' the exit of level 0 is kept
    component_example --> App : number

    ' get_number_unit.puml           (level 2)
    App -> unit_1 : GetNumber()                 ' same sender, same method, child of level 1
    unit_1 -> unit_2 : GetData()                ' new: unit_1 uses unit_2
    unit_1 -> Platform : Log()                  ' the exit is kept
    unit_1 --> App : number

Compared with ``App -> safety_software_seooc_example : GetNumber()``, these first calls do not
zoom into it:

.. code-block:: text

    App -> component_example : Fetch()             ' other method
    Client -> component_example : GetNumber()      ' other sender
    App -> sub_component_example : GetNumber()     ' grandchild, not a direct child

For a zoom the following rules apply:

- The call that zooms shall be the first call of its diagram.
- Every call the black box makes to an element outside it or to its environment (``Log()`` to
  ``Platform`` above) shall also appear in at least one zooming diagram, so nothing is lost when
  zooming in.
- A zooming diagram shall not use architecture elements outside the zoomed element, except the
  sender, the partners shown in the overview (``App``, ``Platform``) and the elements those partners
  call, and not the zoomed element itself.
- Close each synchronous zoomed call (``->``) with ``-->``, ``return`` (after a call with ``++``
  or an ``activate``) or ``deactivate``, in the overview and in each zooming diagram. A call inside
  it needs a reply only if it is zoomed itself; calls to the environment need no reply. An
  asynchronous call (``->>``) needs no reply.

In the rendered documentation the label of the zoomed call (``GetNumber()`` in
``get_number_seooc.puml``) links to the zooming diagram. The arrow and the lifeline are not
clickable, and a call from an ``!include`` fragment gets no link. A zooming diagram that does not
pass these rules is reported and not linked. The ``dependable_element`` computes the links into
``diagram_links.json``.

Show More Detail at the Same Level
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

A call with no calls from its receiver or descendants in its window can link to another diagram that repeats the same sender,
receiver, non-empty method and synchronous or asynchronous call kind as its first call, and
adds calls from the receiver or its descendants inside that window:

.. code-block:: text

    ' overview
    App -> unit_1 ++ : GetNumber()
    return number

    ' detail
    App -> unit_1 ++ : GetNumber()
    unit_1 -> unit_2 ++ : GetData()
    return data
    return number

Participants are matched by identity, not alias. When both calls write arguments, they must
match (same count, each equal; ``Mode::kSet`` equals ``kSet`` and ``HandleType handle`` equals
``handle``); otherwise arguments are not compared, so unrelated scenarios with identical calls may
link. A detail whose arguments differ is not a refinement and is not reported. Synchronous windows
must close in both diagrams;
unclosed windows are not linked and do not cause same-level closure findings. The detailed
receiver stays visible and may call other architecture elements; normal sequence and API checks
still apply. Two windows without receiver-originated calls or two with such calls are not linked at
the same level. Zoom findings of the same call do not remove a same-level link.

An asynchronous call (``->>``) has no reply, so each diagram ends its window with
``ref over Receiver : score-window-end`` on every path; replies and ``deactivate`` do not replace
it. The documentation build hides a marker written on one line:

.. code-block:: text

    ' overview
    unit_1 ->> unit_2 : GetData()
    ref over unit_2 : score-window-end

    ' detail
    unit_1 ->> unit_2 : GetData()
    unit_2 ->> Platform : Log()
    ref over unit_2 : score-window-end

A second call into the receiver before the marker, and a marker that ends no asynchronous call or
names more than one receiver, are reported (``SameLevelAsyncWindowOverlap``,
``SameLevelAsyncWindowEndInvalid``). A call into the receiver from an element that the window
called is a callback and does not count as a second call; entries in different cases of one
``alt`` with ``else`` do not overlap. The sample SEooC contains both
examples (``get_number_unit_overview.puml`` and ``get_data_async_overview.puml``).

Refine an ``alt`` Case
~~~~~~~~~~~~~~~~~~~~~~

To refine one part of a diagram, e.g. each case of an ``alt``, put a reference box naming the
refining diagram by its ``@startuml`` name:

.. code-block:: text

    ' overview
    App -> Service ++ : Create(handle)
    alt setter
        ref over Service, Store : arch-ref proxy_create_setter
    else getter
        ref over Service, Store : arch-ref proxy_create_getter
    end
    return proxy

The named diagram shall exist once, use only architecture elements inside the participants of
``ref over`` (this includes the diagrams it refers to in turn) and not lead back to the referring
diagram. When one case of an ``alt`` holds an ``arch-ref``, every other case with calls shall hold
one too; an ``alt`` without ``else`` is read as ``opt`` and is not checked. The calls behind an
``arch-ref`` are not calls of the enclosing diagram: they count as exits and calls of a zoom
window, not of a same-level window. In the rendered documentation the box text links
to the named diagram; this also holds for a box whose text stands on its own line
(``ref over A, B`` / ``arch-ref name`` / ``end ref``). A box written in an ``!include`` fragment or
inside ``critical`` is not linked. Findings are ``InteractionRefInvalid``,
``InteractionRefTargetMissing``, ``InteractionRefTargetAmbiguous``,
``InteractionRefParticipantOutsideBoundary``, ``InteractionRefCycle`` and
``InteractionRefCaseUncovered``. Findings of sequence refinement show the enclosing groups (e.g.
``loop "for all fields" > case "setter"``) as ``sequence context``; ``ZoomExitMissing`` shows the
groups of the overview call as ``overview context``. The sample SEooC contains an example
(``get_data_variants.puml``).

Reusing Diagram Parts
~~~~~~~~~~~~~~~~~~~~~~

A diagram can ``!include`` a fragment, a ``.iuml`` file of statements without ``@startuml``, to
share them between diagrams. List the fragment in any view. The path of a directive is relative to
the directory of the file holding it, not to the workspace root:

.. code-block:: text

    ' sequence.puml
    @startuml sequence
    participant A
    participant B
    !include subdiagrams/handshake.iuml
    @enduml

.. code-block:: starlark

    architectural_design(
        name    = "my_arch",
        dynamic = [
            "sequence.puml",
            "subdiagrams/handshake.iuml",
        ],
    )

A ``.iuml`` file is not a diagram: it is neither parsed on its own nor documented, and diagrams of
every view may include it. It must be a source file in the package of the target or below it, as
must every ``.puml`` of a view that holds fragments. An
error inside it names its own file and line. ``unit_design`` does not support fragments.

Public API
------------

The public API view describes the **interface your SEooC exposes to its environment**. They define a clear interface
for the user of the dependable element and state which functions of the dependable element are carrying the safety
related information.

As a proof for their safety relevance for each public method a FMEA should be carried out. This is documented by linking each method to a safety analysis:
the build generates one ``ApiMethod`` TRLC record per public method (all overloads) and per free function of the public API class diagrams (the view accepts class diagrams only), and
``FailureMode`` records reference them (via the ``interface`` field), enabling traceability from each failure mode back to the architecture.
Attributes, enums, typedefs and non-public members yield no record.
Constructors and destructors are public methods like any other and get a record each (``<Class>_<Class>``, ``<Class>_destructor``).
Method ``const`` qualification is retained as a trailing qualifier in each recorded
signature, after the parameter list and before ``noexcept`` when present.
Const and non-const overloads remain distinct signatures within the same
``ApiMethod`` record, for example ``bool Engine::Check()`` and
``bool Engine::Check() const``; exact duplicate signatures are listed only once.
The records live in a generated ``public_api.trlc`` of the ``architectural_design`` target (reports show this file as item location, not the ``.puml`` source); list the target in the ``deps`` of ``failure_modes``
and ``import`` its TRLC package in the failure mode file. The ``package`` attribute names that package and is required with ``public_api``.
The generated records are checked independently of any ``failure_modes`` by
``bazel test //pkg:<name>_public_api_trlc_test``.

PlantUML
~~~~~~~~~

.. uml:: ../_assets/SeoocExample_PublicApi.puml
   :align: center
   :alt: SEooC example public API

.. literalinclude:: ../_assets/SeoocExample_PublicApi.puml
   :language: text
   :lines: 14-

Bazel
~~~~~~

.. code-block:: starlark

    architectural_design(
        name       = "my_arch",
        package    = "my_arch_api",
        public_api = ["public_api.puml"],
    )

Internal API
--------------

The internal API view documents interfaces exposed **between components inside the SEooC** that are not part of the public boundary — for example, a service one component provides to a sibling component. These diagrams are parsed like static/dynamic views, but their FlatBuffers output is tracked separately via ``ArchitecturalDesignInfo.internal_api`` for downstream validation. Unlike ``public_api``, they do not generate failure-mode traceability items.

PlantUML
~~~~~~~~~

Model the interface inside the namespace of the owning component so its fully-qualified name reflects the containment hierarchy:

.. uml:: ../_assets/SeoocExample_InternalApi.puml
   :align: center
   :alt: SEooC example internal API

.. literalinclude:: ../_assets/SeoocExample_InternalApi.puml
   :language: text
   :lines: 14-

Bazel
~~~~~~

.. code-block:: starlark

    architectural_design(
        name         = "my_arch",
        internal_api = ["internal_api.puml"],
    )

.. _rst-and-markdown-wrappers:

RST and Markdown Wrappers
----------------------------

When you want to combine a diagram with text, create an RST or Markdown file that embeds the diagram using the ``.. uml::`` directive (RST) or the MyST equivalent.

**RST wrapper example:**

.. code-block:: rst

    Static Architecture
    -------------------

    The following diagram shows the component structure of MySeooc.

    .. uml:: MySeooc_StaticDesign.puml

Include both the wrapper file *and* the referenced ``.puml`` file in the same Bazel list — the build needs both:

.. code-block:: starlark

    architectural_design(
        name   = "my_arch",
        static = [
            "static_design.rst",          # wrapper with prose
            "MySeooc_StaticDesign.puml",  # diagram referenced by the wrapper
        ],
    )

Rule Reference: ``architectural_design``
-------------------------------------------

For the complete ``architectural_design`` attribute reference, see :ref:`architectural_design <rule-architectural-design>` in the rule index.
