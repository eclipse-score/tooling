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

Installation
============

With `Bazelisk <https://github.com/bazelbuild/bazelisk>`_ installed as
``bazel``, add ``score_tooling`` to your module, or try the standalone example
first. The default Sphinx toolchain is registered for you. The ``unit`` rule
also needs a libclang toolchain, which you register yourself; copy
``bazel/toolchains/BUILD`` and the ``--extra_toolchains`` line of ``.bazelrc``
from the minimal example, see :doc:`tutorial/setup`.

.. tab-set::

   .. tab-item:: MODULE.bazel

      Use the latest `release <https://github.com/eclipse-score/tooling/releases>`_
      as ``<version>``:

      .. code-block:: starlark

         bazel_dep(name = "score_tooling", version = "<version>")

   .. tab-item:: Minimal example

      .. code-block:: shell

         git clone https://github.com/eclipse-score/tooling.git
         cd tooling/bazel/rules/rules_score/examples/minimal
         bazel build //:my_element_doc

      Open ``bazel-bin/my_element_doc/html/index.html`` for the result.

Follow the :doc:`tutorial <tutorial/index>` to see how it fits together, or
browse the :doc:`examples`. Need extra Sphinx extensions or a custom theme? See
the :doc:`../user_guide/documentation`.

AI skills (optional)
--------------------

``score_tooling`` ships Copilot skills (``score-*`` in ``.github/skills``) that
document how to use ``rules_score``: architecture, requirements, safety analysis
and testing. Sync them into your repository so your assistant has the same
guidance locally.

.. tab-set::

   .. tab-item:: BUILD

      Register the targets in the root package:

      .. code-block:: starlark

         load("@score_tooling//skills_sync:sync_skills.bzl", "sync_skills")

         sync_skills()

   .. tab-item:: Sync

      Copy the current skills into ``.github/skills``. Outdated copies are
      overwritten and skills that ``score_tooling`` no longer ships are removed:

      .. code-block:: shell

         bazel run //:sync_skills

   .. tab-item:: CI check

      Fail if the committed skills are missing, outdated or stale for the
      ``score_tooling`` version in use. Wire it into CI so upstream skill
      updates are caught:

      .. code-block:: shell

         bazel test //:sync_skills.check

If ``.github/skills`` has its own ``BUILD`` file, the default glob in the root
package cannot see the skill files. Define a filegroup that lists them in that
package and pass it with
``sync_skills(repo_skills_target = "//.github/skills:skills")``.
