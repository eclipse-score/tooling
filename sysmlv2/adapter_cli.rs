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

use std::{collections::BTreeMap, fs, path::PathBuf, process};

use clap::Parser;
use component_serializer::ComponentSerializer;
use diagnostics::ToolError;
use diagnostics_cli::Reporter;
use hierarchy_adapter::adapt;

#[derive(Parser)]
#[command(about = "Convert SCORE architecture full JSON to a component-diagram FlatBuffer")]
struct Args {
    #[arg(long)]
    input: PathBuf,
    #[arg(long)]
    library: PathBuf,
    #[arg(long)]
    output: PathBuf,
    /// Also write the component metamodel as JSON for inspection.
    #[arg(long)]
    json_output: Option<PathBuf>,
}

fn run(args: Args) -> Result<(), ToolError> {
    let read = |path: &PathBuf| {
        fs::read_to_string(path)
            .map_err(|error| ToolError::io(format!("Failed to read {}", path.display()), error))
    };
    let source = args.input.to_string_lossy();
    let architecture = adapt(&read(&args.input)?, &read(&args.library)?, &source)?;
    eprintln!("note: source locations refer to input JSON; line 0 means the toolkit export supplies no source line");
    let buffer = ComponentSerializer::serialize(
        &architecture.components,
        architecture.name.as_deref(),
        Some(&source),
    );
    fs::write(&args.output, buffer).map_err(|error| {
        ToolError::io(format!("Failed to write {}", args.output.display()), error)
    })?;
    if let Some(path) = args.json_output {
        let components: BTreeMap<_, _> = architecture.components.iter().collect();
        let json = serde_json::json!({"name": architecture.name, "components": components});
        let text = serde_json::to_string_pretty(&json).map_err(|error| {
            ToolError::Input(format!("Failed to serialize architecture JSON: {error}"))
        })?;
        fs::write(&path, text + "\n")
            .map_err(|error| ToolError::io(format!("Failed to write {}", path.display()), error))?;
    }
    Ok(())
}

fn main() {
    let reporter = Reporter::default();
    let code = match run(Args::parse()) {
        Ok(()) => reporter.succeed(),
        Err(error) => reporter.tool_error(&error),
    };
    process::exit(code);
}
