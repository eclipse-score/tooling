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
"""Documentation subtrees: how work products hand their docs to a dependable element.

A work product builds its subtree with `docs_tree()` and returns it as `SphinxSourcesInfo`;
the dependable element places all subtrees in one tree with `stage_docs()`.

A *fileset* is `struct(files, prefix, strip_prefix)`: each file belongs at
`prefix + file.short_path.removeprefix(strip_prefix)` of that tree.
"""

load("@bazel_skylib//lib:paths.bzl", "paths")
load("//bazel/rules/rules_score:providers.bzl", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "doc_dir", "doc_path")

_DOC_EXTENSIONS = [
    "rst",
    "md",
    "inc",
    "puml",
    "iuml",
    "plantuml",
    "png",
    "svg",
    "jpg",
    "jpeg",
    "gif",
    "json",
    "pdf",
    "csv",
    "txt",
    "yaml",
    "yml",
]

def filter_doc_files(files):
    """Returns the files with a documentation extension."""
    return [f for f in files if f.extension in _DOC_EXTENSIONS]

def is_document_file(file):
    """Returns whether `file` is a toctree document (.rst or .md)."""
    return file.extension in ["rst", "md"]

def page_of(path):
    """Returns the doc path of the document at `path`."""
    return path.removesuffix(".rst").removesuffix(".md")

def find_common_directory(files):
    """Returns the longest directory path shared by `files`.

    Uses `short_path`: a source file's `.path` and a generated file's `.path` share no
    prefix, which would flatten the staged tree.

    Args:
        files: List of File.

    Returns:
        The directory, or "" if there is none.
    """
    if not files:
        return ""

    common_parts = paths.dirname(files[0].short_path).split("/")
    for file in files[1:]:
        dir_parts = paths.dirname(file.short_path).split("/")
        matching = []
        for index in range(min(len(common_parts), len(dir_parts))):
            if common_parts[index] != dir_parts[index]:
                break
            matching.append(common_parts[index])
        common_parts = matching
        if not common_parts:
            break
    return "/".join(common_parts)

def compute_relative_path(file, common_dir):
    """Returns the path of a file below a directory.

    Args:
        file: File.
        common_dir: Directory, from `find_common_directory`.

    Returns:
        Path of `file` below `common_dir`, or its basename when it is not below it.
    """
    file_dir = paths.dirname(file.short_path)
    if not common_dir or file_dir == common_dir:
        return file.basename

    # Compare path segments: "docs2" is not below "docs".
    if not file_dir.startswith(common_dir + "/"):
        return file.basename
    return file_dir[len(common_dir):].lstrip("/") + "/" + file.basename

def _same_label_error(path, label):
    return "'{}' would be staged twice from {}; two of its files resolve to the same relative path -- rename one".format(path, label)

def assets_by_path(label, pairs):
    """Builds the `assets` of `docs_tree()`.

    Args:
        label: Label of the rule, named in the error.
        pairs: List of (path, File).

    Returns:
        Dict from path to File. Fails when two files share a path.
    """
    assets = {}
    for path, file in pairs:
        existing = assets.setdefault(path, file)
        if existing != file:
            fail("{}: '{}' would be staged by both {} and {}; rename one of the conflicting files".format(
                label,
                path,
                existing.short_path,
                file.short_path,
            ))
    return assets

def assets_below_common_directory(label, files):
    """Builds the `assets` of `docs_tree()`: each file at its path below the common directory."""
    common_dir = find_common_directory(files)
    return assets_by_path(label, [(compute_relative_path(f, common_dir), f) for f in files])

def _filesets_at(directory, pairs):
    """Places each file of `pairs` at its path below `directory`; the path ends its `short_path`."""
    by_strip_prefix = {}
    for path, file in pairs:
        by_strip_prefix.setdefault(file.short_path.removesuffix(path), []).append(file)
    return [
        struct(files = tuple(group), prefix = directory, strip_prefix = strip_prefix)
        for strip_prefix, group in by_strip_prefix.items()
    ]

def _filesets(directory, common_dir, files):
    """Places `files` below `directory`, at their paths below `common_dir`."""
    return _filesets_at(directory, [(compute_relative_path(file, common_dir), file) for file in files])

def filesets_at(kind, label, pairs):
    """Returns filesets placing each file of `pairs` (path, File) at its path, without copies.

    Each path must be the end of the file's `short_path`.
    """
    return _filesets_at(doc_dir(kind, label) + "/", pairs)

def filesets_below_common_directory(kind, label, files):
    """Returns filesets placing `files` at their paths below their common directory, without copies."""
    return _filesets(doc_dir(kind, label) + "/", find_common_directory(files), files)

def document_entries(kind, label, asset_paths):
    """Returns the doc paths of the documents among `asset_paths` of the element `label`."""
    return [
        doc_path(kind, label, page_of(path))
        for path in asset_paths
        if page_of(path) != path
    ]

def fileset_dests(fileset):
    """Returns (path in the doc tree, File) for every file of `fileset`."""
    return [
        (fileset.prefix + f.short_path.removeprefix(fileset.strip_prefix), f)
        for f in fileset.files
    ]

def plan_staging(filesets):
    """Merges `filesets` into one tree.

    The same file may arrive twice, e.g. requirements shared by two components.

    Args:
        filesets: List of filesets.

    Returns:
        struct(files, errors): dict from path in the tree to File, and one message per
        collision of two files: on one path, or as `.rst` and `.md` of one page.
    """
    files = {}
    documents = {}
    errors = []
    for fileset in filesets:
        for dest, file in fileset_dests(fileset):
            existing = files.get(dest)
            if existing == file:
                continue
            if existing != None:
                if existing.owner == file.owner:
                    errors.append(_same_label_error(dest, file.owner))
                else:
                    errors.append("'{}' would be staged by both {} and {}; rename one of the conflicting files".format(
                        dest,
                        existing.owner,
                        file.owner,
                    ))
                continue
            page = page_of(dest)
            if page != dest:
                other = documents.setdefault(page, dest)
                if other != dest:
                    errors.append("'{}' ({}) and '{}' ({}) are the same page; rename one of the conflicting files".format(
                        other,
                        files[other].owner,
                        dest,
                        file.owner,
                    ))
                    continue
            files[dest] = file
    return struct(files = files, errors = errors)

def docs_tree(ctx, kind, pages = {}, assets = {}, entries = None, children = [], upstream = []):
    """Declares the documentation subtree of a work product below `<name>_docs/`.

    Args:
        ctx: Rule context.
        kind: Documentation kind of the element, see `docs_layout.bzl`.
        pages: Dict from path in the subtree to page content.
        assets: Dict from path in the subtree to the File to symlink there.
        entries: Doc paths the parent lists in its toctree. Defaults to the `index.rst` page,
            if there is one.
        children: `SphinxSourcesInfo` of the subtrees this one contains, see `docs_of()`.
        upstream: `SphinxSourcesInfo` listed in the deprecated `deps` field only.

    Returns:
        struct(info, files, outputs): the `SphinxSourcesInfo`, the depset of own files and a
        dict from path in the subtree to the declared File.
    """
    root = ctx.label.name + "_docs/"
    outputs = {}
    for path, content in pages.items():
        outputs[path] = ctx.actions.declare_file(root + path)
        ctx.actions.write(output = outputs[path], content = content)
    for path, file in assets.items():
        if path in outputs:
            fail("{}: {}".format(ctx.label, _same_label_error(path, ctx.label)))
        outputs[path] = ctx.actions.declare_file(root + path)
        ctx.actions.symlink(output = outputs[path], target_file = file)

    filesets = []
    if outputs:
        path, output = outputs.items()[0]
        filesets.append(struct(
            files = tuple(outputs.values()),
            prefix = doc_dir(kind, ctx.label) + "/",
            strip_prefix = output.short_path.removesuffix(path),
        ))

    if entries == None:
        entries = [doc_path(kind, ctx.label)] if "index.rst" in pages else []

    # The deprecated fields tell the pages without a toctree entry from the other files.
    directory = doc_dir(kind, ctx.label) + "/"
    listed = {entry: True for entry in entries}
    unlisted = [f for path, f in outputs.items() if is_document_file(f) and page_of(directory + path) not in listed]
    own = depset(outputs.values())
    info = SphinxSourcesInfo(
        entries = entries,
        files = depset(filesets, transitive = [child.files for child in children]),
        # Deprecated fields, for rules outside rules_score.
        srcs = depset([f for f in outputs.values() if f not in unlisted]),
        deps = depset(transitive = [own] + [other.deps for other in children + upstream]),
        aux_srcs = depset(unlisted, transitive = [child.aux_srcs for child in children]),
    )
    return struct(info = info, files = own, outputs = outputs)

def legacy_fileset(kind, target):
    """Places the files of a `SphinxSourcesInfo` without `entries` and `files`.

    The files keep their paths below their common directory. Only documents in `srcs` get a
    toctree entry; other documents in `deps` and `aux_srcs` are placed without one.

    Args:
        kind: Documentation kind the target is used as.
        target: Target providing `SphinxSourcesInfo`.

    Returns:
        struct(entries, filesets).
    """

    # buildifier: disable=print
    print("{}: SphinxSourcesInfo without `entries` and `files` is deprecated and will be removed in 4.0.0; return them as docs_tree() does.".format(target.label))

    sources = target[SphinxSourcesInfo]
    doc_files = filter_doc_files(sources.deps.to_list())
    aux_srcs = getattr(sources, "aux_srcs", None)
    aux_files = aux_srcs.to_list() if aux_srcs else []
    own = {f: True for f in sources.srcs.to_list()}
    common_dir = find_common_directory(doc_files + aux_files)
    directory = doc_dir(kind, target.label) + "/"

    entries = []
    placed = []
    for file, is_aux in [(f, False) for f in doc_files] + [(f, True) for f in aux_files]:
        placed.append(file)
        if not is_aux and is_document_file(file) and file in own:
            entries.append(page_of(directory + compute_relative_path(file, common_dir)))
    return struct(entries = entries, filesets = _filesets(directory, common_dir, placed))

def docs_of(kind, target):
    """Returns the `SphinxSourcesInfo` of `target` with `entries` and `files`.

    Args:
        kind: Documentation kind the target is used as; places the files of a target whose
            provider lacks them.
        target: Target providing `SphinxSourcesInfo`.

    Returns:
        SphinxSourcesInfo.
    """
    sources = target[SphinxSourcesInfo]
    if hasattr(sources, "files"):
        return sources
    legacy = legacy_fileset(kind, target)
    return SphinxSourcesInfo(
        entries = legacy.entries,
        files = depset(legacy.filesets),
        srcs = sources.srcs,
        deps = sources.deps,
        aux_srcs = getattr(sources, "aux_srcs", depset()),
    )

def stage_docs(ctx, infos, root = None):
    """Symlinks the files of all subtrees below `<root>/`.

    Fails the rule when two files collide.

    Args:
        ctx: Rule context.
        infos: List of `SphinxSourcesInfo`, see `docs_of()`.
        root: Output directory, by default the target name.

    Returns:
        List of the staged files.
    """
    plan = plan_staging(depset(transitive = [info.files for info in infos]).to_list())
    if plan.errors:
        fail("{}: {}".format(ctx.label, "; ".join(plan.errors)))

    root = root or ctx.label.name
    staged = []
    for dest, file in plan.files.items():
        declare = ctx.actions.declare_directory if file.is_directory else ctx.actions.declare_file
        output = declare(root + "/" + dest)
        ctx.actions.symlink(output = output, target_file = file)
        staged.append(output)
    return staged
