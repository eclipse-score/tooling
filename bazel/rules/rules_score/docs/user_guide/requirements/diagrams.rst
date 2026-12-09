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

.. _requirements-images:

Images and Diagrams in Descriptions
===================================

A ``description`` can embed images and PlantUML diagrams; they render next to the
requirement text.

.. tab-set::

   .. tab-item:: Image

      ``![alt](path)`` becomes an RST ``.. image::`` directive:

      .. code-block:: trlc

         ScoreReq.CompReq COMP_002 {
             description = '''The system shall expose the following architecture.

             ![Architecture overview](diagrams/arch.png)'''
             safety       = ScoreReq.Asil.B
             derived_from = [MySeooc.FEAT_001@1]
             version      = 1
         }

   .. tab-item:: PlantUML

      Any RST directive (``.. uml::``, ``.. image::``, ``.. figure::``) is passed
      through unmodified:

      .. code-block:: trlc

         ScoreReq.CompReq COMP_003 {
             description = '''The `ClientConnection` shall maintain a state machine.

             .. uml:: client_connection_states.puml'''
             safety       = ScoreReq.Asil.B
             derived_from = [MySeooc.FEAT_001@1]
             version      = 1
         }

      Rendered:

      .. admonition:: COMP_003

         The ``ClientConnection`` shall maintain a state machine.

         .. uml:: ../../_assets/client_connection_states.puml

Declare each referenced file in ``image_srcs`` (``assumed_system_requirements``,
``feature_requirements``, ``component_requirements``) so it is staged next to the
rendered ``.rst``. The path in the directive must match the file's
package-relative path:

.. code-block:: starlark

   component_requirements(
       name = "comp_req",
       srcs = ["docs/requirements.trlc"],
       image_srcs = [
           "diagrams/arch.png",
           "//path/to:client_connection_states.puml",
       ],
   )

.. warning::

   Use ``.png`` (or ``.puml``) for images in requirements, not ``.svg``. SVG
   files exported by diagram editors often keep their text in ``foreignObject``
   elements, which many viewers and converters leave out, so labels go missing
   outside a browser. A ``.png`` looks the same everywhere.
