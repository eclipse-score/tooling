# *******************************************************************************
# Copyright (c) 2025 Contributors to the Eclipse Foundation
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

"""
Safety analysis (FMEA – Failure Mode and Effects Analysis) build rules for S-CORE projects.

The analysis is split into stages: the measures (AoUs, component requirements)
do not reference the root causes; the assessments in ``safety_analysis``
reference both:

  1. ``failure_modes`` – the ``FailureMode`` records and their lobster file
     (see ``failure_modes.bzl``).
  2. ``safety_analysis`` – the root causes, the page and the typed
     ``SafetyAnalysisInfo``. Takes the ``.puml`` fault-tree diagrams (``srcs``,
     ``fta_package``; defaults to a name derived from the target), the failure modes, the ``safety_measures``
     (``assumptions_of_use`` / ``component_requirements`` /
     ``assumed_system_requirements`` targets) and the
     ``assessments``: ``.trlc`` files holding the ``RootCauseAssessment`` records
     that argue why each root cause is addressed by measures, or does not apply.
     ``puml_cli`` (``--fta-output-dir`` mode) parses the
     ``$FailureMode``/``$RootCause``/gate macro calls of each diagram and emits
     ``fta_events.trlc`` — the generated ``ScoreReq.RootCause`` records, each
     linking to the ``FailureMode`` records of its tree (see
     ``puml_fta::render_trlc_stub``). The assessments reference the root causes
     as ``<fta_package>.<RootCause>``.
  3. ``fault_trees`` – deprecated (removal in 4.0.0) stand-alone producer of the
     root causes; ``safety_analysis(fault_trees = ...)`` consumes it.

``safety_analysis`` generates a single, failure-mode-centric
``safety_analysis.rst`` page: an overview summary table followed by one section
per failure mode.  Each section carries the full failure-mode safety attributes
and one card per root cause (``RootCause``) with the rationale and the measures
(``AoU``, ``CompReq``, ``AssumedSystemReq``) of its assessment.  A "Fault Trees" section
shows every fault-tree diagram once (``.. uml::``).
Failure modes not covered by any fault tree, and measures no assessment lists,
are still rendered so nothing is dropped.

Pipeline of ``safety_analysis``:

  1. **Stub** (``puml_cli``) – the root causes from the diagrams. Diagram defects
     only warn here; the test of the target checks them strictly.
  2. **Assembly** (``safety_analysis_assembler``) – a single in-process TRLC parse
     (via the extended ``TRLCRST`` library) over ``fta_events.trlc`` plus the
     FailureMode / RootCauseAssessment / AoU / CompReq / AssumedSystemReq records renders the
     overview table, the root-cause cards and the fault-tree diagrams into
     ``safety_analysis.rst``. It does not judge consistency.
     Each source diagram is staged (symlinked) alongside ``safety_analysis.rst``,
     unmodified, so ``.. uml:: <basename>`` resolves in the Sphinx tree. It also writes
     each diagram with ``url of`` links to the cards of the page; a ``DiagramRender`` action
     draws that copy to ``<basename>.puml.score.svg``, which Sphinx embeds.
  3. **Lobster** (``lobster-trlc``) – root cause assessment traceability,
     driven by real TRLC references (``root_causes``, ``measures``) rather than
     alias-name matching.

``SafetyAnalysisInfo`` carries the lobster files per level and the AoU targets;
the ``dependability_analysis`` and the ``dependable_element`` consume it.
``AnalysisInfo`` (lobster files keyed by file name) and
``SafetyAnalysisProviderInfo`` stay for compatibility.  The page and its diagrams
travel via ``SphinxSourcesInfo``.

``safety_analysis`` is a **test rule**.  ``bazel test`` runs the strict diagram
check (``puml_cli --fta-check``), the TRLC consistency checks of
``safety_analysis_check`` and the traceability check of its LOBSTER report:
Public API <- Failure Modes <- Root Causes <- Root Cause Assessments.
``maturity`` governs all three.  The public API is that of the
``architectural_design`` targets in the ``deps`` of the failure modes, and every
one of its operations needs a failure mode.
"""

load("@lobster//:lobster.bzl", "subrule_lobster_html_report", "subrule_lobster_report", "subrule_lobster_trlc")
load("@trlc//:trlc.bzl", "TrlcProviderInfo")
load("//bazel/rules/rules_score:providers.bzl", "AnalysisInfo", "AssumedSystemRequirementsInfo", "AssumptionsOfUseInfo", "ComponentRequirementsInfo", "FailureModesInfo", "FaultTreesInfo", "SafetyAnalysisInfo", "SafetyAnalysisProviderInfo")
load("//bazel/rules/rules_score/private:diagram_svgs.bzl", "DIAGRAM_RENDER_ATTRS", "draw_diagrams")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "doc_path")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "assets_by_path", "docs_tree")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "LOBSTER_RELOCATE_ATTR", "MERGE_LOBSTER_ITEMS_ATTR", "lobster_level", "merge_lobster_files", "relocate_lobster")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "LOBSTER_CI_ATTR", "build_lobster_report")
load("//bazel/rules/rules_score/private:maturity.bzl", "is_development", "maturity_attr", "maturity_metadata", "tool_flag")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")
load("//bazel/rules/rules_score/private:verdict.bzl", "lobster_ci_step", "verdict_test")

_LETTERS = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
_IDENTIFIER_CHARS = _LETTERS + "0123456789_"

def _default_fta_package(label):
    """Convert a Bazel *label* into a valid TRLC package identifier, best effort.

    A valid identifier is an ASCII letter followed by ASCII letters, digits and ``_``.

    Package and name are joined with ``__`` so equally named targets of
    different packages get distinct packages in one TRLC build. The repository
    is left out: it differs between a root build and a build as a dependency,
    which would change the package that downstream records reference.
    Non-identifier characters (e.g. ``-``, ``/``) become ``_``; a result not
    starting with a letter gets a leading ``P``.

    A ``_fta`` suffix is appended: TRLC rejects packages whose name is "too
    similar" (same modulo case/underscores) to another declared package, and
    FailureMode/RootCauseAssessment packages conventionally use a PascalCase form
    of the very same target name (e.g. target ``my_safety_analysis`` + package
    ``MySafetyAnalysis``) -- using the bare sanitized name here would then always
    collide with that package.
    """
    name = "__".join([p for p in [label.package, label.name] if p])
    out = "".join([c if c in _IDENTIFIER_CHARS else "_" for c in name.elems()])
    if not out or out[0] not in _LETTERS:
        out = "P" + out
    return out + "_fta"

# ============================================================================
# Root-cause (FTA) processing helper
# ============================================================================

def _lobster_trlc(ctx, trlc_files, config, output_name):
    """Runs lobster-trlc over *trlc_files*; unlike subrule_lobster_trlc the output name is free."""
    output = ctx.actions.declare_file(output_name)
    ctx.actions.run(
        executable = ctx.executable._lobster_trlc,
        inputs = trlc_files + [config],
        outputs = [output],
        arguments = ["--config", config.path, "--out", output.path],
        mnemonic = "LobsterTrlc",
        progress_message = "lobster-trlc {}".format(output.path),
    )
    return output

def _process_root_causes(ctx, fta_package, puml_inputs):
    """Generate the TRLC stub of the fault-tree diagrams.

    ``puml_cli`` (FTA mode) parses the ``$FailureMode``/``$RootCause``/gate macro
    calls straight from each diagram and emits ``fta_events.trlc`` into ``{label}/``
    (the generated ``RootCause`` records, package *fta_package*; see
    ``puml_fta::render_trlc_stub``) and ``fault_trees.json`` (what each diagram
    draws; see ``puml_fta::render_fault_trees_json``).

    The diagrams are *not* rewritten; ``safety_analysis`` stages them unmodified.
    Their ``!include fta_metamodel.puml`` is resolved at render time via the docs
    toolchain's global PlantUML include path (the metamodel is shipped with
    the registered ``sphinx_toolchain``).

    Args:
        ctx: Rule context.
        fta_package: TRLC package name for the generated ``fta_events.trlc``.
        puml_inputs: The authored ``.puml`` diagrams.

    Returns:
        Tuple ``(puml_inputs, fta_events_trlc, sarif, fault_trees_json)``.
        ``puml_inputs`` is empty when there are no PlantUML inputs;
        ``fta_events_trlc`` and ``fault_trees_json`` are always Files (empty
        when there are no diagrams); ``sarif`` is the SARIF findings File, or
        ``None`` when there are no diagrams.
    """
    fta_events_trlc = ctx.actions.declare_file("{}/fta_events.trlc".format(ctx.label.name))
    fault_trees_json = ctx.actions.declare_file("{}/fault_trees.json".format(ctx.label.name))

    # Diagrams are staged and located by basename.
    by_basename = {}
    for src in puml_inputs:
        if src.basename in by_basename:
            fail("{}: srcs share the file name '{}' ({} and {}); diagrams are staged by file name, so rename one.".format(
                ctx.label,
                src.basename,
                by_basename[src.basename].short_path,
                src.short_path,
            ))
        by_basename[src.basename] = src

    if not puml_inputs:
        # No fault trees: the assembler still runs, rendering every failure
        # mode without root causes. No `import ScoreReq`: with zero records TRLC
        # flags it as unused.
        ctx.actions.write(
            fta_events_trlc,
            "// no root cause diagrams\npackage {}\n".format(fta_package),
        )
        ctx.actions.write(fault_trees_json, json.encode({"version": 1, "trees": []}) + "\n")
        return [], fta_events_trlc, None, fault_trees_json

    sarif = ctx.actions.declare_file("{}/fta_events.sarif".format(ctx.label.name))

    # `--source-name` makes the findings name the workspace path, not the
    # exec-root one.
    args = ctx.actions.args()
    for src in puml_inputs:
        args.add("--file", src.path)
        args.add("--source-name", src.short_path)
    args.add("--sarif-output", sarif)
    args.add("--fta-output-dir", fta_events_trlc.dirname)
    args.add("--fta-package", fta_package)
    args.add("--log-level", get_log_level(ctx))
    ctx.actions.run(
        inputs = puml_inputs,
        outputs = [fta_events_trlc, fault_trees_json, sarif],
        executable = ctx.executable._puml_cli,
        arguments = [args],
        progress_message = "Processing root cause FTA diagrams for %s" % ctx.label.name,
    )

    return puml_inputs, fta_events_trlc, sarif, fault_trees_json

def _unseen_files(depsets, known):
    """Files of *depsets* whose path is not in *known*; adds them to *known*."""
    files = []
    for f in depset(transitive = depsets).to_list():
        if f.path not in known:
            known[f.path] = True
            files.append(f)
    return files

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _fault_trees_impl(ctx):
    fta_package = ctx.attr.fta_package if ctx.attr.fta_package else _default_fta_package(ctx.label)

    diagrams, fta_events_trlc, sarif, fault_trees_json = _process_root_causes(ctx, fta_package, ctx.files.srcs)

    # fta_events.trlc ``import``s every FailureMode package its RootCause
    # records reference, so the failure mode files travel with it in every
    # lobster-trlc input set and in the provider's deps.
    fm_infos = [dep[TrlcProviderInfo] for dep in ctx.attr.deps]
    fm_files = depset(transitive = [info.reqs for info in fm_infos] + [info.deps for info in fm_infos])
    spec = depset(ctx.files.spec, transitive = [info.spec for info in fm_infos])

    lobster_files = {}
    if diagrams:
        trlc_files = [fta_events_trlc] + fm_files.to_list() + spec.to_list()
        lobster_files["fta_root_causes.lobster"] = relocate_lobster(
            ctx,
            subrule_lobster_trlc(trlc_files, ctx.file._rc_lobster_config)[0],
            fta_events_trlc,
            trlc_files,
            "{}/fta_root_causes.lobster".format(ctx.label.name),
            diagrams,
        )

    return [
        DefaultInfo(files = depset([fta_events_trlc] + lobster_files.values())),
        OutputGroupInfo(sarif = depset([sarif] if sarif else [])),
        FaultTreesInfo(
            fta_package = fta_package,
            fta_events = fta_events_trlc,
            fault_trees = fault_trees_json,
            diagrams = diagrams,
            lobster_files = lobster_files,
        ),
        # Lets safety_analysis resolve `<fta_package>.<RootCause>`.
        TrlcProviderInfo(
            spec = spec,
            reqs = depset([fta_events_trlc]),
            deps = fm_files,
        ),
    ]

def _traceability_report(ctx, public_api, lobster_files, assessments):
    """Builds the report Public API <- Failure Modes <- Root Causes <- Assessments."""
    failure_modes = [lobster_files[name] for name in ["failuremodes.lobster"] if name in lobster_files]
    root_causes = [lobster_files[name] for name in ["fta_root_causes.lobster"] if name in lobster_files]
    return build_lobster_report(
        ctx,
        config_name = "{}/traceability_config.yaml".format(ctx.label.name),
        levels = [
            lobster_level("requirements", "Public API", public_api),
            lobster_level(
                "requirements",
                "Failure Modes",
                failure_modes,
                trace_to = ["Public API"] if public_api else [],
                emit_empty = True,
            ),
            lobster_level(
                "activity",
                "Root Causes",
                root_causes,
                trace_to = ["Failure Modes"],
                emit_empty = True,
            ),
            lobster_level(
                "requirements",
                "Root Cause Assessments",
                assessments,
                trace_to = ["Root Causes"],
                emit_empty = True,
            ),
        ],
    )

def _safety_analysis_impl(ctx):
    has_srcs = bool(ctx.files.srcs)
    if has_srcs and ctx.attr.fault_trees:
        fail("{}: set either srcs or fault_trees, not both.".format(ctx.label))
    if not has_srcs and not ctx.attr.fault_trees:
        fail("{}: set srcs or the deprecated fault_trees.".format(ctx.label))
    if ctx.attr.fault_trees and ctx.attr.fta_package:
        fail("{}: fta_package belongs to the fault_trees target when fault_trees is set.".format(ctx.label))

    if ctx.attr.fault_trees:
        fault_trees = ctx.attr.fault_trees[FaultTreesInfo]
        fault_trees_trlc = ctx.attr.fault_trees[TrlcProviderInfo]
        fta_package = fault_trees.fta_package
        fta_events_trlc = fault_trees.fta_events
        fault_trees_json = fault_trees.fault_trees
        diagrams = fault_trees.diagrams
        ft_deps = fault_trees_trlc.deps
        ft_spec = fault_trees_trlc.spec

        # The `fault_trees` target holds the findings of its diagrams.
        sarif = None
    else:
        fta_package = ctx.attr.fta_package if ctx.attr.fta_package else _default_fta_package(ctx.label)
        diagrams, fta_events_trlc, sarif, fault_trees_json = _process_root_causes(ctx, fta_package, ctx.files.srcs)
        ft_deps = depset()
        ft_spec = depset()

    # The page shows each diagram under its basename; the drawn SVG is of the copy with its links.
    linked = {
        diagram.basename: ctx.actions.declare_file("{}/linked/{}".format(ctx.label.name, diagram.basename))
        for diagram in diagrams
    }

    fm_infos = [fm[TrlcProviderInfo] for fm in ctx.attr.failure_modes]
    failuremode_files = depset(transitive = [info.reqs for info in fm_infos]).to_list()
    failuremode_file_set = {f: True for f in failuremode_files}

    # Failure mode files the root causes import. Parsed with the page, but only
    # the records of ``failure_modes`` are rendered and traced.
    fm_context_files = [
        f
        for f in depset(transitive = [ft_deps] + [info.deps for info in fm_infos]).to_list()
        if f not in failuremode_file_set
    ]
    fta_and_fm_files = [fta_events_trlc] + failuremode_files + fm_context_files

    # The records of the measure targets are rendered. The TRLC they resolve
    # against (their deps) is only parsed, so records held there (e.g. a
    # received AoU a component requirement derives from) are not treated as
    # measures of this analysis. The fault-tree files are passed separately.
    measure_targets = ctx.attr.safety_measures
    aou_targets = [m for m in measure_targets if AssumptionsOfUseInfo in m]
    assessment_files = ctx.files.assessments
    infos = [measure[TrlcProviderInfo] for measure in measure_targets]
    spec_files = depset(ctx.files.spec, transitive = [ft_spec] + [info.spec for info in fm_infos + infos]).to_list()
    known = {f.path: True for f in fta_and_fm_files + assessment_files + spec_files}
    measure_files = _unseen_files([info.reqs for info in infos], known)
    context_files = _unseen_files([info.deps for info in infos], known)
    all_trlc = depset(fta_and_fm_files + assessment_files + measure_files + context_files + spec_files)
    all_trlc_files = all_trlc.to_list()

    # 1. Assemble safety_analysis.rst from the generated FTA stub + TRLC records (single in-process parse).
    safety_analysis_rst = ctx.actions.declare_file("{}/safety_analysis.rst".format(ctx.label.name))

    args = ctx.actions.args()
    args.add("--output", safety_analysis_rst.path)
    args.add("--template", ctx.file._template.path)
    args.add("--title", ctx.label.name)
    args.add("--metadata", "\n".join(maturity_metadata(ctx.attr.maturity)))
    args.add("--fta-package", fta_package)
    args.add("--fta-events", fta_events_trlc.path)
    args.add("--fault-trees", fault_trees_json.path)
    args.add_all("--diagrams", diagrams)
    if linked:
        args.add("--linked-diagrams-dir", linked.values()[0].dirname)
    args.add("--log-level", get_log_level(ctx))
    if failuremode_files:
        args.add("--failuremodes")
        args.add_all(failuremode_files)
    if assessment_files:
        args.add("--assessments")
        args.add_all(assessment_files)
    if measure_files:
        args.add("--safetymeasures")
        args.add_all(measure_files)
    dep_files = spec_files + fm_context_files + context_files
    if dep_files:
        args.add("--dep-files")
        args.add_all(dep_files)
    ctx.actions.run(
        inputs = depset([ctx.file._template, fault_trees_json] + diagrams, transitive = [all_trlc]),
        outputs = [safety_analysis_rst] + linked.values(),
        executable = ctx.executable._safety_analysis_assembler,
        arguments = [args],
        progress_message = "Assembling safety-analysis page for %s" % ctx.label.name,
    )

    rendered = draw_diagrams(
        ctx,
        "fault_trees",
        [(file, name) for name, file in linked.items()],
        maturity = ctx.attr.maturity,
        origins = {diagram.basename: diagram for diagram in diagrams},
    )

    # 2. Lobster traceability: failure modes (merged over the failure_modes
    # targets), root causes (from the fault trees) and the assessments.
    lobster_files = {}
    if ctx.attr.fault_trees:
        lobster_files.update(ctx.attr.fault_trees[FaultTreesInfo].lobster_files)
    elif diagrams:
        trlc_files = [fta_events_trlc] + failuremode_files + fm_context_files + spec_files
        lobster_files["fta_root_causes.lobster"] = relocate_lobster(
            ctx,
            _lobster_trlc(
                ctx,
                trlc_files,
                ctx.file._rc_lobster_config,
                "{}/fta_root_causes.trlc.lobster".format(ctx.label.name),
            ),
            fta_events_trlc,
            trlc_files,
            "{}/fta_root_causes.lobster".format(ctx.label.name),
            diagrams,
        )
    fm_lobster_files, _ = merge_lobster_files(
        ctx,
        depset(transitive = [fm[FailureModesInfo].srcs for fm in ctx.attr.failure_modes]).to_list(),
        "{}/failuremodes.lobster".format(ctx.label.name),
    )
    if fm_lobster_files:
        lobster_files["failuremodes.lobster"] = fm_lobster_files[0]

    if assessment_files:
        lobster_files["assessments.lobster"], _ = subrule_lobster_trlc(
            all_trlc_files,
            ctx.file._assessments_lobster_config,
        )

    # 3. Scope of the analysis for the safety_analysis_check TRLC plugin. The
    # measures are the own records of the measure targets, whether or not
    # another list already holds the file.
    check_config = ctx.actions.declare_file("{}/safety_analysis_check.json".format(ctx.label.name))
    ctx.actions.write(check_config, json.encode({
        "failure_modes": [f.short_path for f in failuremode_files],
        "assessments": [f.short_path for f in assessment_files],
        "measures": [f.short_path for f in depset(transitive = [info.reqs for info in infos]).to_list()],
        "fta_events": [fta_events_trlc.short_path],
    }))

    # 4. Test: strict diagram check, then the TRLC consistency checks.
    steps = []
    test_inputs = all_trlc_files + [check_config]
    if diagrams:
        steps.append(struct(
            tool = ctx.attr._puml_cli_check,
            args = ["--fta-check"] + [arg for f in diagrams for arg in ("--file", f.short_path)],
            warn_message = "WARNING: fault-tree diagram check failed (maturity=development)" if is_development(ctx.attr.maturity) else None,
        ))
        test_inputs.extend(diagrams)
    steps.append(struct(
        tool = ctx.attr._trlc_check_runner,
        args = ["--brief"] +
               [arg for check in ctx.attr._trlc_checks for arg in ("--check", check)] +
               ["--check-config", check_config.short_path] +
               tool_flag(ctx.attr.maturity, "--warn-only") +
               [f.short_path for f in all_trlc_files],
    ))
    public_api = depset(transitive = [
        # Providers built without the field (older downstream rules) contribute none.
        getattr(fm[FailureModesInfo], "public_api_lobster_files", depset())
        for fm in ctx.attr.failure_modes
    ]).to_list()
    report_assessments = []
    if assessment_files:
        report_assessments = [_lobster_trlc(
            ctx,
            all_trlc_files,
            ctx.file._sa_assessments_lobster_config,
            "{}/sa_assessments.lobster".format(ctx.label.name),
        )]
    traceability = _traceability_report(ctx, public_api, lobster_files, report_assessments)
    steps.append(lobster_ci_step(ctx, traceability.report, ctx.attr.maturity))
    test_inputs.append(traceability.report)
    verdict = verdict_test(ctx, steps = steps, inputs = test_inputs)

    # The page embeds each diagram with ``.. uml:: <basename>``, so the diagrams lie beside the page.
    docs = docs_tree(
        ctx,
        "safety_analysis",
        assets = assets_by_path(
            ctx.label,
            [("safety_analysis.rst", safety_analysis_rst)] +
            [(diagram.basename, diagram) for diagram in diagrams] +
            rendered.drawn,
        ),
        entries = [doc_path("safety_analysis", ctx.label, "safety_analysis")],
    )

    def _single(name):
        return depset([lobster_files[name]]) if name in lobster_files else depset()

    return [
        DefaultInfo(
            executable = verdict.executable,
            files = depset([docs.outputs[diagram.basename] for diagram in diagrams] + [safety_analysis_rst, traceability.report, traceability.html_report] + lobster_files.values()),
            runfiles = verdict.runfiles,
        ),
        OutputGroupInfo(
            sarif = depset(([sarif] if sarif else []) + ([rendered.sarif] if rendered.sarif else [])),
            score_svg = depset([svg for _, svg in rendered.drawn]),
        ),
        AnalysisInfo(
            name = ctx.label.name,
            lobster_files = lobster_files,
        ),
        SafetyAnalysisInfo(
            name = ctx.label.name,
            failure_mode_lobster = _single("failuremodes.lobster"),
            root_cause_lobster = _single("fta_root_causes.lobster"),
            assessment_lobster = _single("assessments.lobster"),
            aou_targets = aou_targets,
            rst = safety_analysis_rst,
            maturity = ctx.attr.maturity,
        ),
        SafetyAnalysisProviderInfo(aou_targets = aou_targets),
        docs.info,
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_fault_trees = rule(
    implementation = _fault_trees_impl,
    doc = "Generates the fault-tree root-cause TRLC stub from FTA PlantUML diagrams and the " +
          "root-cause lobster traceability file. Build-only rule.",
    attrs = dict(
        {
            "srcs": attr.label_list(
                allow_files = [".puml"],
                mandatory = False,
                doc = "FTA PlantUML diagram files.  " +
                      "The ``fta_events.trlc`` TRLC stub is generated from them.",
            ),
            "deps": attr.label_list(
                providers = [[FailureModesInfo, TrlcProviderInfo]],
                mandatory = False,
                doc = "``failure_modes`` targets holding the failure modes the diagrams reference.",
            ),
            "spec": attr.label_list(
                allow_files = [".rsl", ".trlc"],
                default = [Label("//bazel/rules/rules_score/trlc/config:score_requirements_model")],
                doc = "TRLC model specification files (``.rsl``) required for import resolution. " +
                      "Defaults to the S-CORE requirements model.",
            ),
            "fta_package": attr.string(
                mandatory = False,
                default = "",
                doc = "TRLC package name for the generated ``fta_events.trlc`` stub file " +
                      "(the ``RootCause`` records generated from ``srcs``). " +
                      "Defaults to a sanitized form of the target's package and name.",
            ),
            "_puml_cli": attr.label(
                default = Label("//plantuml/parser/puml_cli:puml_cli"),
                executable = True,
                allow_files = True,
                cfg = "exec",
                doc = "puml_cli binary used in FTA mode to extract fta_events.trlc.",
            ),
            "_rc_lobster_config": attr.label(
                default = Label("//bazel/rules/rules_score/lobster/config:fta_root_causes_config"),
                allow_single_file = True,
                doc = "lobster-trlc YAML config for generated RootCause records.",
            ),
        },
        **dict(VERBOSITY_ATTR, **LOBSTER_RELOCATE_ATTR)
    ),
    subrules = [subrule_lobster_trlc],
)

_safety_analysis_test = rule(
    implementation = _safety_analysis_impl,
    doc = "Generates the root causes from the fault-tree diagrams and renders a failure-mode-centric safety-analysis page (overview table, one section per " +
          "failure mode with its root causes and measures, and the fault-tree diagrams) and lobster " +
          "traceability files and report. The test runs the diagram, TRLC consistency and traceability checks.",
    attrs = dict(
        {
            "failure_modes": attr.label_list(
                providers = [[FailureModesInfo, TrlcProviderInfo]],
                mandatory = False,
                doc = "``failure_modes`` targets whose records are rendered and traced.",
            ),
            "srcs": attr.label_list(
                allow_files = [".puml"],
                mandatory = False,
                doc = "FTA PlantUML diagram files; the root causes (``fta_events.trlc``) are generated from them. " +
                      "Set either ``srcs`` or ``fault_trees``.",
            ),
            "fta_package": attr.string(
                mandatory = False,
                default = "",
                doc = "TRLC package of the root causes generated from ``srcs``; the assessments reference them as " +
                      "``<fta_package>.<RootCause>``. Defaults to a sanitized form of the target's package and name " +
                      "with an ``_fta`` suffix; set it explicitly for assessments to reference.",
            ),
            "fault_trees": attr.label(
                providers = [[FaultTreesInfo, TrlcProviderInfo]],
                mandatory = False,
                doc = "Deprecated; removal in 4.0.0. ``fault_trees`` target providing the root causes. Use ``srcs`` (and ``fta_package``).",
            ),
            "safety_measures": attr.label_list(
                providers = [
                    [AssumptionsOfUseInfo, TrlcProviderInfo],
                    [ComponentRequirementsInfo, TrlcProviderInfo],
                    [AssumedSystemRequirementsInfo, TrlcProviderInfo],
                ],
                mandatory = False,
                doc = "Measures addressing the root causes: TRLC ``assumptions_of_use`` / ``component_requirements`` / ``assumed_system_requirements`` " +
                      "targets. Only the own records of a target are rendered; the targets in its ``deps`` are used to resolve references only.",
            ),
            "assessments": attr.label_list(
                allow_files = [".trlc"],
                mandatory = False,
                doc = "``.trlc`` files with the ``RootCauseAssessment`` records of this analysis. " +
                      "Every root cause is listed by exactly one assessment; the measures of an " +
                      "assessment are own records of ``safety_measures``.",
            ),
            "spec": attr.label_list(
                allow_files = [".rsl", ".trlc"],
                default = [Label("//bazel/rules/rules_score/trlc/config:score_requirements_model")],
                doc = "TRLC model specification files (``.rsl``) required for import resolution. " +
                      "Defaults to the S-CORE requirements model.",
            ),
            "maturity": maturity_attr(
                doc = "'release' (default) fails `bazel test` on diagram, consistency or traceability findings and the docs build on PlantUML rejections; " +
                      "'development' emits warnings, embeds PlantUML error SVGs and reports render findings as SARIF.",
            ),
            "_sa_assessments_lobster_config": attr.label(
                default = Label("//bazel/rules/rules_score/lobster/config:sa_assessments_config"),
                allow_single_file = True,
                doc = "lobster-trlc YAML config for the assessments in the traceability report.",
            ),
            "_puml_cli_check": attr.label(
                default = Label("//plantuml/parser/puml_cli:puml_cli"),
                executable = True,
                cfg = config.exec(exec_group = "test"),
                doc = "puml_cli binary running the strict fault-tree diagram check (--fta-check).",
            ),
            "_trlc_check_runner": attr.label(
                default = Label("//bazel/rules/rules_score:trlc_check_runner"),
                executable = True,
                cfg = config.exec(exec_group = "test"),
                doc = "trlc CLI with the safety_analysis_check plugin; maturity controls error vs. warning.",
            ),
            "_trlc_checks": attr.string_list(
                default = ["trlc_checks.safety_analysis_check"],
                doc = "Plugin modules the trlc_check_runner runs, each passed as --check.",
            ),
            "_safety_analysis_assembler": attr.label(
                default = Label("//bazel/rules/rules_score:safety_analysis_assembler"),
                executable = True,
                allow_files = True,
                cfg = "exec",
                doc = "Safety-analysis page assembler (imports the extended TRLCRST library).",
            ),
            "_assessments_lobster_config": attr.label(
                default = Label("//bazel/rules/rules_score/lobster/config:assessments_config"),
                allow_single_file = True,
                doc = "lobster-trlc YAML config for RootCauseAssessment records.",
            ),
            "_puml_cli": attr.label(
                default = Label("//plantuml/parser/puml_cli:puml_cli"),
                executable = True,
                allow_files = True,
                cfg = "exec",
                doc = "puml_cli binary used in FTA mode to extract fta_events.trlc.",
            ),
            "_rc_lobster_config": attr.label(
                default = Label("//bazel/rules/rules_score/lobster/config:fta_root_causes_config"),
                allow_single_file = True,
                doc = "lobster-trlc YAML config for generated RootCause records.",
            ),
            "_lobster_trlc": attr.label(
                default = Label("@lobster//:lobster-trlc"),
                executable = True,
                cfg = "exec",
            ),
            "_template": attr.label(
                default = Label("//bazel/rules/rules_score:templates/safety_analysis.template.rst"),
                allow_single_file = True,
                doc = "RST template for the safety-analysis page (single ``{body}`` placeholder).",
            ),
        },
        **(
            VERBOSITY_ATTR |
            MERGE_LOBSTER_ITEMS_ATTR |
            LOBSTER_RELOCATE_ATTR |
            LOBSTER_CI_ATTR |
            DIAGRAM_RENDER_ATTRS
        )
    ),
    subrules = [subrule_lobster_trlc, subrule_lobster_report, subrule_lobster_html_report],
    test = True,
)

# ============================================================================
# Public Macros
# ============================================================================

def fault_trees(
        name,
        srcs = [],
        deps = [],
        spec = None,
        fta_package = None,
        testonly = True,
        **kwargs):
    """Define the fault trees of a safety analysis: the root causes of the failure modes.

    FTA diagrams passed via ``srcs`` are preprocessed to extract fault-tree
    topology, emitted as strongly-typed TRLC ``RootCause`` records
    (``fta_events.trlc``, package ``fta_package``), each linking to the
    ``FailureMode`` records of its tree.

    The target emits ``TrlcProviderInfo`` (FTA stub; failure modes as deps).
    A ``safety_analysis`` target consumes it via ``fault_trees``; its
    ``assessments`` reference the root causes.

    Args:
        name: {type}`str` Target name.
        srcs: {type}`list[label]` FTA PlantUML diagram files (``.puml``).
        deps: {type}`list[label]` ``failure_modes`` targets holding the failure modes the diagrams
            reference.
        spec: {type}`list[label] | None` TRLC model specification files (``.rsl``) for resolving imports.
            Defaults to the S-CORE requirements model. Override only when using
            a custom TRLC schema.
        fta_package: {type}`str | None` TRLC package name for the generated ``fta_events.trlc``
            stub file. Defaults to a sanitized form of the target's package
            and ``name`` with an ``_fta`` suffix. Set it explicitly if targets
            from different repositories or similarly named packages would collide.
        testonly: {type}`bool` Defaults to True: the ``failure_modes`` in ``deps`` are
            testonly.
        **kwargs: {type}`dict` Additional arguments (e.g. ``visibility``, ``tags``).

    Deprecated:
        Pass `srcs` (and `fta_package`) to `safety_analysis`; removal in 4.0.0.
    """

    # buildifier: disable=print
    print("fault_trees //{}:{} is deprecated; pass srcs (and fta_package) to safety_analysis instead. It will be removed in 4.0.0.".format(native.package_name(), name))
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    _fault_trees(
        name = name,
        srcs = srcs,
        deps = deps,
        spec = spec,
        fta_package = fta_package or "",
        testonly = testonly,
        **kwargs
    )

def safety_analysis(
        name,
        fault_trees = None,
        failure_modes = [],
        safety_measures = [],
        assessments = [],
        spec = None,
        srcs = [],
        fta_package = None,
        maturity = "release",
        testonly = True,
        **kwargs):
    """Define a safety analysis (FMEA - Failure Mode and Effects Analysis) following S-CORE process guidelines.

    Generates a single, failure-mode-centric ``safety_analysis.rst`` page: an overview
    summary table followed by one section per failure mode (failure-mode detail and
    one card per root cause with its assessment), plus the fault-tree diagrams.

    Every root cause is assessed by a ``RootCauseAssessment`` record in
    ``assessments``: a rationale plus the ``AoU`` (own, preventive measure) /
    ``CompReq`` (control measure) / ``AssumedSystemReq`` (assumed by the system) records
    that address it, or no measures when the root cause does not apply. Pass the targets holding those records as
    ``safety_measures``; they appear on the page and in the traceability report.
    The ``AoU`` targets among them are the AoUs the ``dependable_element`` exposes
    and forwards to its dependees.

    This is a **test rule**.  ``bazel test`` runs the strict fault-tree diagram
    check (``puml_cli --fta-check``: duplicate aliases, dangling root causes and
    transfer gates) and the TRLC consistency checks (references, measures, ASIL
    rules, one assessment per root cause).  The traceability from the public API
    is tested by the ``dependable_element`` that includes this target.

    The root causes are generated from the FTA diagrams in ``srcs``
    (``fta_events.trlc``, package ``fta_package``); the assessments reference them
    as ``<fta_package>.<RootCause>``.

    Args:
        name: {type}`str` Target name.
        fault_trees: {type}`label | None` Deprecated, removal in 4.0.0: ``fault_trees`` target providing
            the root causes. Use ``srcs`` (and ``fta_package``) instead.
        srcs: {type}`list[label] | None` FTA PlantUML diagram files (``.puml``). Set either ``srcs`` or ``fault_trees``.
        fta_package: {type}`str | None` TRLC package of the generated root causes. Defaults to a sanitized
            form of the target's package and ``name`` with an ``_fta`` suffix; set it explicitly for
            assessments to reference.
        failure_modes: {type}`list[label]` ``failure_modes`` targets whose records are rendered and
            traced. Every failure mode a root cause references must be listed.
        safety_measures: {type}`list[label]` TRLC ``assumptions_of_use`` / ``component_requirements`` /
            ``assumed_system_requirements`` targets whose records the assessments list as measures. Only the
            own records of a target are rendered; the targets in its ``deps``
            are used to resolve references. Sphinx-Needs targets are not accepted.
        assessments: {type}`list[label]` ``.trlc`` files holding the ``RootCauseAssessment`` records.
            Each root cause is listed by exactly one assessment; other record
            types in these files are rejected. An assessment's ASIL must be at
            least that of its failure modes and no greater than its measures' ASIL.
        spec: {type}`list[label] | None` TRLC model specification files (``.rsl``) for resolving imports.
            Defaults to the S-CORE requirements model. Override only when using
            a custom TRLC schema.
        maturity: {type}`str` 'release' (default) fails ``bazel test`` on diagram or
            consistency findings; 'development' only warns.
        testonly: {type}`bool` Defaults to True: ``failure_modes`` are testonly.
        **kwargs: {type}`dict` Additional arguments (e.g. ``visibility``, ``tags``).
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    _safety_analysis_test(
        name = name,
        spec = spec,
        fault_trees = fault_trees,
        srcs = srcs,
        fta_package = fta_package or "",
        failure_modes = failure_modes,
        safety_measures = safety_measures,
        assessments = assessments,
        maturity = maturity,
        testonly = testonly,
        **kwargs
    )
