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

"""Repository rule exposing files of the standalone example modules as documentation sources.

The example modules (`examples/seooc`, `examples/integrator`, ...) cannot be part of the root
module, so the user guide cannot reference their files as labels. This rule copies the selected
files into a repository that stages them as a `sphinx_docs_library` below `docs/examples/`.
`BUILD` files are staged as `BUILD.txt` so that they do not form packages.
"""

# Only file types that are never parsed as Sphinx sources.
_EXTENSIONS = [".puml", ".iuml", ".trlc", ".yaml", ".h", ".cpp"]

# Starlark has no recursion; bounds the directory walk.
_MAX_DIRECTORIES = 1000

def _staged_name(relative_path):
    if relative_path.endswith("/BUILD") or relative_path == "BUILD":
        return relative_path + ".txt"
    return relative_path

def _copy(rctx, root, relative_path):
    rctx.file(_staged_name(relative_path), rctx.read(root.get_child(relative_path)), executable = False)

def _example_sources_impl(rctx):
    root = rctx.path(rctx.attr.anchor).dirname
    for relative_path in rctx.attr.srcs:
        _copy(rctx, root, relative_path)
    pending = list(rctx.attr.dirs)
    for _ in range(_MAX_DIRECTORIES):
        if not pending:
            break
        directory = pending.pop()
        for entry in root.get_child(directory).readdir():
            name = entry.basename
            if entry.is_dir:
                # Skips the convenience symlinks of Bazel invocations in the example modules.
                if not name.startswith("bazel-"):
                    pending.append(directory + "/" + name)
            elif name == "BUILD" or any([name.endswith(ext) for ext in _EXTENSIONS]):
                _copy(rctx, root, directory + "/" + name)
    if pending:
        fail("example_sources: more than {} directories below `dirs`".format(_MAX_DIRECTORIES))
    rctx.file("BUILD", """\
load("@rules_python//sphinxdocs:sphinx_docs_library.bzl", "sphinx_docs_library")

sphinx_docs_library(
    name = "example_sources",
    srcs = glob(["**/*"], exclude = ["BUILD"]),
    prefix = "docs/examples/",
    strip_prefix = "../{repo}/{root}",
    visibility = ["//visibility:public"],
)
""".format(repo = rctx.name, root = rctx.attr.strip_prefix))

example_sources = repository_rule(
    implementation = _example_sources_impl,
    attrs = {
        "anchor": attr.label(
            default = Label("//:MODULE.bazel"),
            allow_single_file = True,
            doc = "File in the workspace root; example paths are relative to its directory.",
        ),
        "dirs": attr.string_list(
            doc = "Workspace-relative directories whose files are copied, including subdirectories.",
        ),
        "srcs": attr.string_list(
            doc = "Workspace-relative files that are copied.",
        ),
        "strip_prefix": attr.string(
            doc = "Workspace-relative path prefix removed from the staged documentation paths.",
        ),
    },
    doc = "Copies example module files into a repository staged as Sphinx documentation sources.",
)
