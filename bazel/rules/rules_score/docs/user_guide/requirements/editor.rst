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

.. _requirements-editor:

Edit with the TRLC VS Code Extension
====================================

Edit ``.trlc`` and ``.rsl`` files with the
`TRLC VS Code extension <https://github.com/bmw-software-engineering/trlc-vscode-extension>`_
instead of a plain text editor. It understands the S-CORE requirements model and
reports errors while you type.

.. grid:: 1 1 2 2
   :gutter: 3

   .. grid-item-card:: :octicon:`file-code;1em` Editor features

      - Syntax highlighting
      - Diagnostics from the TRLC parser, shown as you type
      - Auto-completion of types and records
      - Hover on a reference shows the requirement text
      - Go to definition of types and records

   .. grid-item-card:: :octicon:`mark-github;1em` Bazel support
      :class-card: sd-border-primary

      Set ``trlcServer.parseMode`` to ``bazel``. The extension asks Bazel which
      target owns the open file and loads that target and its ``deps``. The
      ``derived_from`` references between the three levels then resolve as in
      the build. The
      ``rules_score`` requirement rules are recognized by default.

The first query against a cold Bazel server can take a while. Other editors
(JetBrains through lsp4ij, Neovim, Emacs) use the same language server, see the
`extension README <https://github.com/bmw-software-engineering/trlc-vscode-extension#use-with-other-editors>`_.

.. button-link:: https://github.com/bmw-software-engineering/trlc-vscode-extension/releases/latest
   :color: primary
   :shadow:

   Download the extension
