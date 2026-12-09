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

Step 0 — Setup
===============

.. grid:: 1 1 3 3
   :gutter: 3

   .. grid-item-card:: :octicon:`pencil;1em` What we do

      Declare the ``dependable_element``: name, ``integrity_level`` and the
      labels of every work product.

   .. grid-item-card:: :octicon:`light-bulb;1em` Why do we do it

      The element is the SEooC boundary. One target defines what ships and at
      which integrity level.

   .. grid-item-card:: :octicon:`verified;1em` What does it solve?

      Evidence scattered over documents, with no single deliverable. Bazel
      rejects unresolved labels; the dependable-element verdict checks integrity
      levels.

Follow the labels the element references:

.. tab-set::

   .. tab-item:: MODULE.bazel

      Add ``score_tooling`` as described in :doc:`../installation`. The example
      also declares the LLVM toolchain that ``unit`` needs for libclang, and the
      C++ and traceability dependencies its targets load:

      .. literalinclude:: ../../examples/minimal/MODULE.bazel
         :language: starlark
         :start-at: bazel_dep(name = "toolchains_llvm"

   .. tab-item:: libclang toolchain

      Register a ``libclang_toolchain`` in ``bazel/toolchains/BUILD`` and select
      it in ``.bazelrc``:

      .. literalinclude:: ../../examples/minimal/bazel/toolchains/BUILD
         :language: starlark
         :start-at: load(

      .. code-block:: text

         common --extra_toolchains=//bazel/toolchains:minimal_libclang_toolchain

   .. tab-item:: BUILD

      .. literalinclude:: ../../examples/minimal/BUILD
         :language: starlark
         :start-after: # tutorial: element
         :end-before: # tutorial: end

``integrity_level`` is one of ``QM``, ``A``, ``B``, ``C`` or ``D``. ``tests = []``
stays empty: unit tests attach to their ``unit`` (:doc:`validation`). The next
steps create every target the element references.

.. button-ref:: requirements
   :ref-type: doc
   :color: primary

   Next: requirements
