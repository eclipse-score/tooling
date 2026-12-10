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
"""Symlink staging of the documentation sources of a dependable element.

Every label's files are staged under `<name>/<section>/<label path>/...` and
two labels claiming one staged path are reported with both labels named.
"""

load("@bazel_skylib//lib:paths.bzl", "paths")
load("//bazel/rules/rules_score:providers.bzl", "ArchitecturalDesignInfo", "AssumedSystemRequirementsInfo", "FeatureRequirementsInfo", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_path")
load("//bazel/rules/rules_score/private:views.bzl", "ARCH_VIEWS")

_DOC_EXTENSIONS = [
    "rst",
    "md",
    "puml",
    "iuml",
    "plantuml",
    "png",
    "svg",
    "inc",
    "json",
    "jpg",
    "jpeg",
    "gif",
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

def find_common_directory(files):
    """Returns the longest directory path shared by `files`, or "" if none.

    Uses `short_path`: a source file's `.path` and a generated file's `.path` share no
    prefix, which would flatten the staged tree.

    Args:
        files: Files whose shared directory is being found.

    Returns:
        The longest shared directory path, or an empty string.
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
    """Returns the path of `file` below `common_dir`, or its basename when it is not below it.

    Args:
        file: File whose relative path is being computed.
        common_dir: Directory path shared by the files.

    Returns:
        The path below `common_dir`, or the file basename.
    """
    file_dir = paths.dirname(file.short_path)
    if not common_dir or file_dir == common_dir:
        return file.basename

    # Compare path segments: "docs2" is not below "docs".
    if not file_dir.startswith(common_dir + "/"):
        return file.basename
    return file_dir[len(common_dir):].lstrip("/") + "/" + file.basename

def architectural_design_root(files, target_name):
    """Returns the staging root of one architectural_design label.

    The files live under `<package>/<target name>/`, but the common directory can sink one
    level deeper; truncating at the target-name segment keeps `<target name>/<view>/...`.

    Args:
        files: Documentation files of the architectural design target.
        target_name: Name of the architectural design target.

    Returns:
        The staging root for the target's files.
    """
    common_dir = find_common_directory(files)
    parts = common_dir.split("/")
    for index in range(len(parts) - 1, -1, -1):
        if parts[index] == target_name:
            return "/".join(parts[:index + 1])
    return common_dir

def new_staging():
    """Returns the state shared by all staging calls of one rule instance.

    `seen` maps each staged path to the label that claimed it; `errors` collects collisions.
    """
    return struct(seen = {}, errors = [])

def check_staged_path(staging, declared_relative_path, source_label):
    """Records a path about to be staged; returns True if it collides and must not be staged.

    A collision appends a message naming the labels to `staging.errors`. Staging a colliding
    path anyway would hit Bazel's action-conflict error before the rule can fail readably.

    Args:
        staging: Shared staging state.
        declared_relative_path: Path being claimed by the file.
        source_label: Label of the file's source target.

    Returns:
        Whether another file already claimed the path.
    """
    existing = staging.seen.get(declared_relative_path)
    if existing == None:
        staging.seen[declared_relative_path] = str(source_label)
    elif existing == str(source_label):
        staging.errors.append(
            "'{}' would be staged twice from {}; two of its files resolve to the same relative path -- rename one".format(
                declared_relative_path,
                source_label,
            ),
        )
    else:
        staging.errors.append(
            "'{}' would be staged by both {} and {}; rename one of the conflicting files".format(
                declared_relative_path,
                existing,
                source_label,
            ),
        )
    return existing != None

def fail_on_staging_errors(ctx, staging):
    """Fails the rule with every recorded collision."""
    if staging.errors:
        fail("dependable_element {}: {}".format(ctx.label, "; ".join(staging.errors)))

def create_artifact_symlink(ctx, section, artifact_file, relative_path):
    """Symlinks `artifact_file` to `<name>/<section>/<relative_path>` and returns the output."""
    output_file = ctx.actions.declare_file(
        ctx.label.name + "/" + section + "/" + relative_path,
    )
    ctx.actions.symlink(output = output_file, target_file = artifact_file)
    return output_file

def _stage_label_files(ctx, section, label, staging, root_of, path_prefix):
    """Stages the files of `label` under `section`; returns (output_files, [(file, doc_ref)]).

    A document file that is not one of the label's own srcs is a transitive dependency and
    is staged in its own section. A doc_ref is returned only for the label's own documents.
    """
    sources = label[SphinxSourcesInfo]
    doc_files = filter_doc_files(sources.deps.to_list())
    aux_files = sources.aux_srcs.to_list() if sources.aux_srcs else []
    if not doc_files and not aux_files:
        return ([], [])

    own_srcs = {f.path: True for f in sources.srcs.to_list()}
    common_dir = root_of(doc_files + aux_files)
    output_files = []
    documents = []
    for artifact_file, is_aux in [(f, False) for f in doc_files] + [(f, True) for f in aux_files]:
        is_document = not is_aux and is_document_file(artifact_file)
        if is_document and artifact_file.path not in own_srcs:
            continue

        relative_path = path_prefix + compute_relative_path(artifact_file, common_dir)
        if check_staged_path(staging, section + "/" + relative_path, label.label):
            continue
        output_files.append(create_artifact_symlink(ctx, section, artifact_file, relative_path))
        if is_document:
            doc_path = section + "/" + relative_path
            documents.append((artifact_file, doc_path.removesuffix(".rst").removesuffix(".md")))
    return (output_files, documents)

def stage_artifact_files(ctx, section, label, staging, path_prefix = ""):
    """Stages one label's files under `section`; returns (output_files, toctree refs)."""
    output_files, documents = _stage_label_files(
        ctx,
        section,
        label,
        staging,
        find_common_directory,
        path_prefix,
    )
    return (output_files, [ref for _, ref in documents])

def stage_artifact_type(ctx, section, staging):
    """Stages every label of the rule attribute `section`, each under its own label path.

    The label path keeps labels exporting the same file names apart and the staged layout
    the same however many labels are attached.

    Args:
        ctx: Rule context of the dependable element index.
        section: Rule attribute and staging section name.
        staging: Shared staging state.

    Returns:
        (output_files, toctree refs)
    """
    output_files = []
    refs = []
    for label in getattr(ctx.attr, section):
        label_files, label_refs = stage_artifact_files(
            ctx,
            section,
            label,
            staging,
            path_prefix = label_path(label.label) + "/",
        )
        output_files.extend(label_files)
        refs.extend(label_refs)
    return (output_files, refs)

def stage_architectural_design(ctx, label, staging, path_prefix = ""):
    """Stages an architectural_design label under `architectural_design`.

    Args:
        ctx: Rule context of the dependable element index.
        label: Architectural design target to stage.
        staging: Shared staging state.
        path_prefix: Prefix added to staged paths.

    Returns:
        (output_files, refs_by_view, unclassified_refs). `refs_by_view` maps each `ARCH_VIEWS`
        view name to the root index of that view; other documents are unclassified.
    """
    output_files, documents = _stage_label_files(
        ctx,
        "architectural_design",
        label,
        staging,
        lambda files: architectural_design_root(files, label.label.name),
        path_prefix,
    )

    view_by_path = {}
    if ArchitecturalDesignInfo in label:
        for view_name, root_index in label[ArchitecturalDesignInfo].view_root_indexes.items():
            if root_index:
                view_by_path[root_index.path] = view_name

    refs_by_view = {view_name: [] for view_name, _ in ARCH_VIEWS}
    unclassified_refs = []
    for artifact_file, doc_ref in documents:
        view_name = view_by_path.get(artifact_file.path)
        if view_name in refs_by_view:
            refs_by_view[view_name].append(doc_ref)
        else:
            unclassified_refs.append(doc_ref)
    return (output_files, refs_by_view, unclassified_refs)

def _stage_requirements(ctx, section, provider, staging):
    output_files = []
    refs = []
    for req_target in ctx.attr.requirements:
        if provider in req_target:
            label_files, label_refs = stage_artifact_files(
                ctx,
                section,
                req_target,
                staging,
                path_prefix = label_path(req_target.label) + "/",
            )
            output_files.extend(label_files)
            refs.extend(label_refs)
    return (output_files, refs)

def stage_dependable_element(ctx, aou_targets):
    """Stages the documentation sources of every section of a dependable element.

    Every label is staged under its own label path. Fails when two labels claim one path.

    Args:
        ctx: Rule context of the dependable element index.
        aou_targets: The assumptions-of-use targets the element owns.

    Returns:
        struct(files, dependability_analysis, checklists, glossary, assumptions_of_use,
        feature_requirements, assumed_system_requirements, architecture_by_view,
        architecture_other): the staged files and the toctree refs of each section.
    """
    staging = new_staging()
    files = []
    refs = {}
    for section in ["dependability_analysis", "checklists", "glossary"]:
        section_files, refs[section] = stage_artifact_type(ctx, section, staging)
        files.extend(section_files)

    refs["assumptions_of_use"] = []
    for aou_target in aou_targets:
        aou_files, aou_refs = stage_artifact_files(
            ctx,
            "assumptions_of_use",
            aou_target,
            staging,
            path_prefix = label_path(aou_target.label) + "/",
        )
        files.extend(aou_files)
        refs["assumptions_of_use"].extend(aou_refs)

    architecture_by_view = {view_name: [] for view_name, _ in ARCH_VIEWS}
    architecture_other = []
    for ad_target in ctx.attr.architectural_design:
        ad_files, view_refs, other_refs = stage_architectural_design(
            ctx,
            ad_target,
            staging,
            path_prefix = label_path(ad_target.label) + "/",
        )
        files.extend(ad_files)
        for view_name, view_doc_refs in view_refs.items():
            architecture_by_view[view_name].extend(view_doc_refs)
        architecture_other.extend(other_refs)

    for section, provider in [
        ("feature_requirements", FeatureRequirementsInfo),
        ("assumed_system_requirements", AssumedSystemRequirementsInfo),
    ]:
        req_files, refs[section] = _stage_requirements(ctx, section, provider, staging)
        files.extend(req_files)

    fail_on_staging_errors(ctx, staging)
    return struct(
        files = files,
        dependability_analysis = refs["dependability_analysis"],
        checklists = refs["checklists"],
        glossary = refs["glossary"],
        assumptions_of_use = refs["assumptions_of_use"],
        feature_requirements = refs["feature_requirements"],
        assumed_system_requirements = refs["assumed_system_requirements"],
        architecture_by_view = architecture_by_view,
        architecture_other = architecture_other,
    )
