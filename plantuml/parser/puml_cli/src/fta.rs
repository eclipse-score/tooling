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

use diagnostics::{Failure, Finding, ToFinding, ToolError};
use log::debug;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use puml_fta::{merge_root_causes, render_fault_trees_json, render_trlc_stub, FaultTree, FtaModel};
use puml_parser::{DiagramParser, ProcedureParserService};
use puml_utils::LogLevel;

use crate::inputs::{
    collect_input_files, output_source_path, require_one_per_file_or_none, validate_source_name,
};
use crate::parsing::fail_on_findings;
use crate::sinks::create_output_dir;
use crate::Args;

/// FTA processing pipeline: parse the fault-tree macro calls straight from
/// each source diagram (the metamodel's ``!procedure`` definitions carry no
/// fault-tree topology themselves) and emit the generated ``fta_events.trlc``
/// stub plus ``fault_trees.json``, the index of what each diagram draws.
/// Diagrams are analysis-only here; they are staged/rendered as-authored by
/// the Bazel rule, not rewritten by this pipeline.
pub fn run_fta(
    args: &Args,
    output_dir: &str,
    fta_package: &str,
    log_level: LogLevel,
) -> Result<(), Failure> {
    let out = create_output_dir(output_dir)?;
    let (trees, paths) = collect_fault_trees(args, false, log_level)?;
    let root_causes = merge_root_causes(&trees)
        .map_err(|e| e.to_finding().with_paths(|name| paths.get(name).cloned()))?;
    fs::write(
        out.join("fta_events.trlc"),
        render_trlc_stub(fta_package, &root_causes),
    )
    .map_err(|e| ToolError::io("Failed to write fta_events.trlc", e))?;
    fs::write(
        out.join("fault_trees.json"),
        render_fault_trees_json(&trees),
    )
    .map_err(|e| ToolError::io("Failed to write fault_trees.json", e))?;
    Ok(())
}

/// `--fta-check` mode: validate diagrams strictly without writing artifacts.
pub fn check_fta(args: &Args, log_level: LogLevel) -> Result<(), Failure> {
    let (trees, paths) = collect_fault_trees(args, true, log_level)?;
    merge_root_causes(&trees)
        .map_err(|e| e.to_finding().with_paths(|name| paths.get(name).cloned()))?;
    Ok(())
}

/// The fault trees of all input diagrams, and the name of each diagram (by its
/// basename) as findings show it: its `--source-name`, else its path. Findings
/// carry the line of the diagram as the author wrote it. The errors of all
/// diagrams are reported together, `strict` or not.
fn collect_fault_trees(
    args: &Args,
    strict: bool,
    log_level: LogLevel,
) -> Result<(Vec<FaultTree>, HashMap<String, String>), Failure> {
    let inputs = collect_input_files(&args.file, args.folders.as_deref())?;
    if inputs.is_empty() {
        return Err(ToolError::Usage("No valid PUML files found.".to_string()).into());
    }
    for name in &args.source_name {
        validate_source_name("source-name", name)?;
    }
    require_one_per_file_or_none(&args.source_name, inputs.len(), "source-name", "input file")?;

    // Process inputs in a deterministic order for reproducible output.
    let mut sorted: Vec<(Rc<PathBuf>, Rc<PathBuf>)> = inputs
        .into_iter()
        .enumerate()
        .map(|(i, file)| {
            let (_, named) = output_source_path(args.source_name.get(i).map(String::as_str), &file);
            (file, named)
        })
        .collect();
    sorted.sort();

    let mut all_trees: Vec<FaultTree> = Vec::new();
    let mut findings = Vec::new();
    // Fault trees reference each diagram by basename; two inputs sharing a
    // basename (in different directories) would be indistinguishable downstream.
    let mut paths: HashMap<String, String> = HashMap::new();

    for (file, named) in &sorted {
        let basename = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
            ToolError::Usage(format!(
                "input path has no valid UTF-8 file name: {}",
                file.display()
            ))
        })?;
        // The metamodel carries only `!procedure` definitions, no fault tree.
        if basename == "fta_metamodel.puml" {
            continue;
        }
        let path = named.to_string_lossy().into_owned();
        if paths.insert(basename.to_string(), path).is_some() {
            return Err(ToolError::Usage(format!(
                "duplicate FTA diagram basename {:?}: inputs in different directories \
                 would be indistinguishable downstream",
                basename,
            ))
            .into());
        }

        let source = fs::read_to_string(file.as_path())
            .map_err(|e| ToolError::io(format!("Failed to read {}", file.display()), e))?;
        match fault_trees(named, basename, &source, log_level, strict) {
            Ok(trees) => all_trees.extend(trees),
            Err(mut errors) => findings.append(&mut errors),
        }

        debug!("Processed FTA diagram: {}", file.display());
    }
    if !findings.is_empty() {
        let findings = findings
            .into_iter()
            .map(|finding| finding.with_paths(|name| paths.get(name).cloned()))
            .collect();
        fail_on_findings(findings, |count| {
            format!("FTA check FAILED with {count} errors:")
        })?;
    }
    Ok((all_trees, paths))
}

/// The fault trees of one diagram, `named` as findings show it.
///
/// Analysis only: the fault-tree topology comes entirely from the
/// `$FailureMode(...)` / `$RootCause(...)` / gate macro *calls*, which the
/// procedure parser reads straight from the source (the `!include
/// fta_metamodel.puml` line is inert text).  The diagram is rendered
/// as-authored by Sphinx/PlantUML, which finds the metamodel via the
/// toolchain's global `plantuml.include.path`.
fn fault_trees(
    named: &Rc<PathBuf>,
    basename: &str,
    source: &str,
    log_level: LogLevel,
    strict: bool,
) -> Result<Vec<FaultTree>, Vec<Finding>> {
    let parsed = ProcedureParserService
        .parse_file(named, source, log_level)
        .map_err(|e| vec![e.to_finding()])?;
    let model = FtaModel::from_procedure_file(&parsed).map_err(|e| e.to_findings_in(basename))?;
    model
        .fault_trees_with(basename, strict)
        .map_err(|e| e.to_findings_in(basename))
}
