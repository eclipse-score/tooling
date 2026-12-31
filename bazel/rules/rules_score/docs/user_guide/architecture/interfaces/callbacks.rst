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

Callbacks
=========

An actor can hand a callable to the SEooC, which the SEooC calls later. Model
it as an interface with the stereotype ``<<callback>>`` in the public API, and
show registration and call in a sequence diagram.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      A callback is a public method the SEooC *calls* instead of offers. The
      call must go to the actor that registered it, with the declared
      arguments.

   .. grid-item-card:: :octicon:`tools;1em` How

      Declare a ``<<callback>>`` interface in ``public_api``, take it as a
      parameter, and register and call it by name in the sequence.

   .. grid-item-card:: :octicon:`verified;1em` Result

    Registered callback values are checked for receiver, type and argument
    count.

Declaring a callback
--------------------

Its public ``operator()`` defines the argument count. Public API methods take
the callback interface as a parameter:

.. tab-set::
   :sync-group: callback-api

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../_assets/callback_public_api.puml
         :align: center
         :alt: Callback interface in the public API

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../../_assets/callback_public_api.puml
         :language: text
         :start-at: @startuml

Rules for the declaration:

- Use ``<<callback>>`` only on interfaces.
- Each callback has exactly one public ``operator()``.
- Each callback is the parameter type of at least one public API method.
- A parameter type that matches several callback interfaces (``Callback`` with
  ``a::Callback`` and ``b::Callback``) is an error: qualify the type.

Registering and calling a callback
----------------------------------

In the sequence diagram the actor registers a value by name and the SEooC later
calls it back by that name:

.. tab-set::
   :sync-group: callback-sequence

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../_assets/callback_sequence.puml
         :align: center
         :alt: Registration and call of a callback

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../../_assets/callback_sequence.puml
         :language: text
         :start-at: @startuml

- The callback goes to the actor that registered it.
- Its type is a required interface of the calling element.
- The argument count matches ``operator()``. Use ``(...)`` to leave the
  arguments unspecified.
- ``&x``, ``std::move(x)`` and ``std::forward<T>(x)`` register ``x``.
- A value passed to an operation without a callback-typed parameter at that
  position is not a registration.

For example, ``MessageCallback::operator()`` above takes two arguments.
Assume ``server`` requires ``MessageCallback`` and ``IServer``:

.. list-table::
   :header-rows: 1
   :widths: 50 50

   * - Sequence call
     - Argument-count check
   * - ``server ->> App : sent_callback(connection, message)``
     - Two arguments; passes after the registration above.
   * - ``server ->> App : sent_callback(connection)``
     - One argument; reports a mismatch after the registration above.
   * - ``server ->> App : sent_callback(...)``
     - Count check skipped; arguments are unspecified.
   * - ``server ->> App : MessageCallback(connection)``
     - Interface name; count is not checked.
   * - ``server ->> App : StartListening(connection)``
     - API method name; count is not checked.

The last two examples assume their labels are not registered callback value
names. A registered value takes precedence over an interface or method with the
same name and is checked against its callback type instead.

Registrations merge across ``alt``, ``opt``, ``loop``, ``break`` and ``par``,
but do not cross sequence diagrams. Details are in the
:doc:`sequence validator <../../../development/validator_specs/sequence_public_api>`.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` The interface is stereotyped
  ``<<callback>>`` and has exactly one public ``operator()``.
- :octicon:`check-circle-fill;1em;sd-text-success` A public method takes it as a
  parameter.
- :octicon:`check-circle-fill;1em;sd-text-success` The sequence registers the
  value before the call.
- :octicon:`check-circle-fill;1em;sd-text-success` The calling element requires
  the callback interface.

.. _callback-checks:

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Callback declaration
     - ``<<callback>>`` is on a non-interface, the interface has no or several
       public ``operator()``, no public method takes it, or its type name is
       ambiguous.
   * - Callback receiver
     - The call goes to another actor than the one that registered the value.
   * - Callback type
     - The type of the registered value is not required by the calling element.
   * - Argument count
     - A resolved callback value has the wrong number of arguments for
       ``operator()``. A variadic parameter accepts extra arguments; ``...``
       skips the count check.
   * - Ambiguous or conflicting registration
     - A name is registered with conflicting types in several branches or
       resolves to several callbacks.

Rule reference
--------------

- :bzl:obj:`architectural_design`
