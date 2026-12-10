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

//! Validation CLI entrypoint.
//!
//! Supports architecture and design validations selected by validation profile.
mod report;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};
use diagnostics::ToolError;
use diagnostics_cli::{init_logging, CliLogLevel, Reporter, EXIT_SUCCESS};
use std::fs;
use std::path::PathBuf;
use std::process;

use validation::{diagram_links, read_profile_inputs, run_profile, Profile, ProfileInputs};

#[derive(Parser, Debug)]
#[command(name = "validation")]
#[command(version = diagnostics_cli::TOOL_VERSION)]
#[command(about = "Validate architecture and design consistency from PlantUML exports")]
struct Args {
    /// Validation profile. Profiles select the validators to run.
    #[arg(long, value_enum)]
    profile: Profile,

    /// JSON file containing input paths for the selected validation profile.
    #[arg(long)]
    inputs: String,

    #[arg(long)]
    output: Option<String>,

    /// Write the findings to this file as SARIF 2.1.0. In a Bazel test, it
    /// defaults to `validation.sarif` among the test outputs.
    #[arg(long)]
    sarif_output: Option<String>,

    /// When set, validation errors are printed as warnings and the tool exits
    /// with code 0. Intended for use during development (maturity=development).
    #[arg(long, default_value_t = false)]
    warn_on_errors: bool,

    /// Log level: error, warn, info, debug, trace
    #[arg(long, value_enum, default_value = "warn")]
    log_level: CliLogLevel,

    /// Write the diagram links (`diagram_links.json`) to this file. Only with
    /// `--profile dependable-element`. Call links lead to refinements that pass
    /// the zoom check; written even when validation fails.
    #[arg(long)]
    links_output: Option<String>,

    /// Write only the diagram links: no validation, no report. Needs
    /// `--links-output`.
    #[arg(
        long,
        default_value_t = false,
        requires = "links_output",
        conflicts_with_all = ["output", "sarif_output", "warn_on_errors"]
    )]
    links_only: bool,
}

fn write_links(path: &str, inputs: &ProfileInputs) -> Result<(), ToolError> {
    let links = diagram_links(inputs).map_err(ToolError::Input)?;
    fs::write(path, links.to_json() + "\n")
        .map_err(|e| ToolError::io(format!("Failed to write diagram links {path}"), e))
}

/// The path of `name` among the outputs of a Bazel test.
fn test_output(name: &str) -> Option<String> {
    std::env::var("TEST_UNDECLARED_OUTPUTS_DIR")
        .ok()
        .map(|dir| format!("{dir}/{name}"))
}

/// Returns the exit code.
fn run(args: Args, reporter: &Reporter) -> Result<i32, ToolError> {
    let output_path = args.output.or_else(|| test_output("validation.log"));
    let inputs = read_profile_inputs(args.profile, &args.inputs).map_err(ToolError::Input)?;
    if let (true, Some(path)) = (args.links_only, &args.links_output) {
        write_links(path, &inputs)?;
        return Ok(EXIT_SUCCESS);
    }
    let profile_run = run_profile(args.profile, &inputs).map_err(ToolError::Input)?;
    if let Some(path) = &args.links_output {
        write_links(path, &inputs)?;
    }
    report::finish_profile_validation(output_path.as_deref(), reporter, args.profile, &profile_run)
}

fn main() {
    let args = Args::parse();
    if args.links_output.is_some() && args.profile != Profile::DependableElement {
        Args::command()
            .error(
                ErrorKind::ArgumentConflict,
                "--links-output needs --profile dependable-element",
            )
            .exit();
    }
    init_logging(args.log_level);
    let sarif_output = args
        .sarif_output
        .clone()
        .or_else(|| test_output("validation.sarif"))
        .filter(|_| !args.links_only);
    let reporter = Reporter::new(args.warn_on_errors)
        .with_sarif_output("validation_cli", sarif_output.map(PathBuf::from));
    let code = run(args, &reporter).unwrap_or_else(|error| reporter.tool_error(&error));
    process::exit(code);
}
