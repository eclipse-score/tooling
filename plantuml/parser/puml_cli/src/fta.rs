// *******************************************************************************
// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache License Version 2.0 which is available at
// <https://www.apache.org/licenses/LICENSE-2.0>
//
// SPDX-License-Identifier: Apache-2.0
// *******************************************************************************

//! `--fta-output-dir` mode: Fault-Tree-Analysis diagrams to `RootCause` TRLC.

use log::debug;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use puml_fta::{merge_root_causes, render_trlc_stub, FaultTree, FtaModel};
use puml_parser::{DiagramParser, ProcedureParserService};
use puml_utils::LogLevel;

use crate::inputs::collect_input_files;
use crate::sinks::create_output_dir;
use crate::Args;

/// FTA processing pipeline: parse the fault-tree macro calls straight from
/// each source diagram (the metamodel's ``!procedure`` definitions carry no
/// fault-tree topology themselves) and emit the generated ``fta_events.trlc``
/// stub. Diagrams are analysis-only here; they are staged/rendered as-authored
/// by the Bazel rule, not rewritten by this pipeline.
pub fn run_fta(
    args: &Args,
    output_dir: &str,
    fta_package: &str,
    log_level: LogLevel,
) -> Result<(), Box<dyn std::error::Error>> {
    let out = create_output_dir(output_dir)?;
    let trees = collect_fault_trees(args, false, log_level)?;
    let root_causes = merge_root_causes(&trees)?;
    fs::write(
        out.join("fta_events.trlc"),
        render_trlc_stub(fta_package, &root_causes),
    )?;
    Ok(())
}

/// `--fta-check` mode: validate the diagrams strictly and write nothing. A
/// duplicate alias and a root cause or transfer gate that connects to no failure
/// mode are errors; all findings of all diagrams are reported together.
pub fn check_fta(args: &Args, log_level: LogLevel) -> Result<(), Box<dyn std::error::Error>> {
    let trees = collect_fault_trees(args, true, log_level)?;
    merge_root_causes(&trees)?;
    Ok(())
}

fn collect_fault_trees(
    args: &Args,
    strict: bool,
    log_level: LogLevel,
) -> Result<Vec<FaultTree>, Box<dyn std::error::Error>> {
    let inputs = collect_input_files(&args.file, args.folders.as_deref())?;
    if inputs.is_empty() {
        return Err("No valid PUML files found.".into());
    }

    // Process inputs in a deterministic order for reproducible output.
    let mut sorted: Vec<Rc<PathBuf>> = inputs.into_iter().collect();
    sorted.sort();

    let mut all_trees: Vec<FaultTree> = Vec::new();
    let mut findings: Vec<String> = Vec::new();
    // Fault trees reference each diagram by basename; two inputs sharing a
    // basename (in different directories) would be indistinguishable downstream.
    let mut seen_basenames: HashSet<String> = HashSet::new();

    for file in &sorted {
        let basename = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
            format!(
                "input path has no valid UTF-8 file name: {}",
                file.display()
            )
        })?;
        // The metamodel carries only `!procedure` definitions, no fault tree.
        if basename == "fta_metamodel.puml" {
            continue;
        }
        if !seen_basenames.insert(basename.to_string()) {
            return Err(format!(
                "duplicate FTA diagram basename {basename:?}: inputs in different directories \
                 would be indistinguishable downstream",
            )
            .into());
        }

        // Analysis only: the fault-tree topology comes entirely from the
        // `$FailureMode(...)` / `$RootCause(...)` / gate macro *calls*, which the
        // procedure parser reads straight from the source (the `!include
        // fta_metamodel.puml` line is inert text).  The diagram is rendered
        // as-authored by Sphinx/PlantUML, which finds the metamodel via the
        // toolchain's global `plantuml.include.path`.
        let source = fs::read_to_string(file.as_path())?;
        let parsed = ProcedureParserService.parse_file(file, &source, log_level)?;
        let model =
            FtaModel::from_procedure_file(&parsed).map_err(|e| format!("FTA {basename}: {e}"))?;
        match model.fault_trees_with(basename, strict) {
            Ok(trees) => all_trees.extend(trees),
            Err(e) if strict => findings.push(e.to_string()),
            Err(e) => return Err(e.into()),
        }

        debug!("Processed FTA diagram: {}", file.display());
    }

    if !findings.is_empty() {
        return Err(findings.join("\n").into());
    }
    Ok(all_trees)
}
