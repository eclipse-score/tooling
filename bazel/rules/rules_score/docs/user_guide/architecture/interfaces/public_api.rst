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

.. _public-api:

Public API
==========

The public API is the **interface your SEooC exposes to its environment**. It
gives the user of the dependable element a clear contract and, because every
public method is an entry point for failures, it is the **basis of the software
safety analysis**.

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`light-bulb;1em` Why

      Each public method is an entry point for failures of the SEooC and needs
      a failure mode to show its safety relevance.

   .. grid-item-card:: :octicon:`tools;1em` How

      Model the SEooC's interfaces as a class diagram, list it in
      ``public_api`` and set ``package``. Reference the generated records from
      ``FailureMode.interface``.

   .. grid-item-card:: :octicon:`verified;1em` Result

      One ``ApiMethod`` TRLC record per method, traced from every failure mode
      back to the architecture.

Modeling
--------

.. steps::

   .. step:: Bind the interface from the SEooC

      In the static design, the ``<<SEooC>>`` element provides the interface at
      the top level, for example
      ``safety_software_seooc_example -d- SampleLibraryAPI`` in
      ``overview_design.puml``. See :ref:`static-interface-bindings`.

   .. step:: Declare the methods

      Write the class diagram in the notation of :doc:`notation`. The interface
      name must equal the bound interface (last segment, case-sensitive).

   .. step:: List the file in ``public_api``

      See Bazel below.

.. tab-set::
   :sync-group: diagram

   .. tab-item:: Rendered
      :sync: rendered

      .. uml:: ../../../examples/seooc/design/public_api.puml
         :align: center
         :alt: SEooC example public API

   .. tab-item:: PlantUML
      :sync: source

      .. literalinclude:: ../../../examples/seooc/design/public_api.puml
         :language: text
         :start-at: @startuml

A callable that the user hands to the SEooC is a callback, see
:doc:`callbacks`.

Bazel
-----

.. code-block:: starlark

    architectural_design(
        name       = "my_arch",
        package    = "my_arch_api",
        public_api = ["public_api.puml"],
    )

The ``package`` attribute names the TRLC package of the generated records and is
required with ``public_api``.

.. _api-method-records:

Generated records for the safety analysis
-----------------------------------------

The build generates one ``ApiMethod`` TRLC record per public method name and per
free function of the public API class diagrams. The failure modes of the
:doc:`safety analysis <../../dependability_analysis>` refer to these records, so
a method cannot be added without becoming visible to the analysis.

The record name is built from the interface UID: the dots become ``_`` (``.`` is
the TRLC separator between package and record, so a record name cannot contain
one), then ``_`` and the method name follow. A free function takes its namespace instead of
the interface, or the prefix ``Free_`` without one. Failure modes
reference the record as ``<package>.<record>``, where ``<package>`` is the
``package`` attribute of the ``architectural_design``:

.. list-table::
   :header-rows: 1
   :widths: 40 60

   * - Part
     - Example
   * - Interface UID
     - ``safety_software_seooc_example.SampleLibraryAPI``
   * - Method
     - ``GetNumber``
   * - Record in package ``sample_seooc_api``
     - ``safety_software_seooc_example_SampleLibraryAPI_GetNumber``

.. literalinclude:: ../../../examples/seooc/safety_analysis/sample_safety_analysis_failure_modes.trlc
   :language: trlc
   :caption: examples/seooc/safety_analysis/sample_safety_analysis_failure_modes.trlc
   :start-at: ScoreReq.FailureMode SampleFailureMode{
   :end-at: }

- All overload signatures of a method are retained in its record. Exact
  duplicate signatures are listed once.
- Constructors and destructors get a record each (``<interface>_<Class>``,
  ``<interface>_destructor``).
- Operators use a readable name, for example ``operator_call`` for
  ``operator()``.
- ``const`` qualification is kept as a trailing qualifier in the signature,
  after the parameter list and before ``noexcept``. Const and non-const
  overloads stay distinct.
- Attributes, enums, typedefs and non-public members yield no record.

The records live in a generated ``public_api.trlc`` of the
``architectural_design`` target; reports show this file as item location, not
the ``.puml`` source. List the target in the ``deps`` of ``failure_modes`` and
``import`` its TRLC package in the failure mode file. The generated records
are checked independently of any ``failure_modes`` by
``bazel test //pkg:<name>``, which runs ``trlc --verify`` on them next to the
validation. ``<name>_public_api_trlc_test`` is a deprecated manual alias of
``<name>``, removed in 4.0.0.

Checklist
---------

.. rst-class:: checklist

- :octicon:`check-circle-fill;1em;sd-text-success` Each public interface is
  bound by the ``<<SEooC>>`` at the top level of the static design.
- :octicon:`check-circle-fill;1em;sd-text-success` It is declared in a class
  diagram listed in ``public_api``, with ``package`` set.
- :octicon:`check-circle-fill;1em;sd-text-success` Every method has a
  ``FailureMode`` that refers to its record.
- :octicon:`check-circle-fill;1em;sd-text-success` Callbacks are declared as
  ``<<callback>>``, see :doc:`callbacks`.

.. _public-api-checks:

Checks
------

.. list-table::
   :header-rows: 1
   :widths: 35 65

   * - Check
     - Fails when
   * - Static design and public API
     - A top-level interface of the static design is not declared in the
       public API, or is not connected to the SEooC boundary.
   * - Actor to SEooC call
     - A call from an actor to the SEooC in a sequence diagram names a method
       that is not declared on a public API interface the called element
       provides.
   * - Failure mode coverage
     - A public method has no ``FailureMode`` that refers to its record.

See the :doc:`public API validator <../../../development/validator_specs/component_public_api>`
and the :doc:`sequence validator <../../../development/validator_specs/sequence_public_api>`.

Rule reference
--------------

- :bzl:obj:`architectural_design`
