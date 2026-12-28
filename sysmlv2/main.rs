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
use class_serializer::ClassSerializer;
use component_serializer::ComponentSerializer;
use diagnostics::ToolError;
use diagnostics_cli::Reporter;
use hierarchy_adapter::{adapt_designs, Architecture, Library};

const SDK_WORKER_STACK_SIZE: usize = 16 * 1024 * 1024;

#[derive(Parser)]
#[command(about = "Convert SysML SCORE architecture to component and class FlatBuffers")]
struct Args {
    /// Component design sources; repeat for multiple files.
    #[arg(long, required_unless_present = "api_design")]
    component_design: Vec<PathBuf>,
    /// API design sources; repeat for multiple files.
    #[arg(long)]
    api_design: Vec<PathBuf>,
    #[arg(long)]
    library: PathBuf,
    /// Directory for fixed-name FlatBuffer and JSON outputs.
    #[arg(long)]
    output_dir: PathBuf,
}

impl Args {
    fn write_component(&self, architecture: &Architecture) -> Result<(), ToolError> {
        if !self.component_design.is_empty() {
            let path = self.output_dir.join("arch_design.comd");
            let buffer = ComponentSerializer::serialize(
                &architecture.components,
                architecture.name.as_deref(),
                None,
            );
            fs::write(&path, buffer).map_err(|error| {
                ToolError::io(format!("Failed to write {}", path.display()), error)
            })?;
            let path = self.output_dir.join("arch_design.json");
            let components: BTreeMap<_, _> = architecture.components.iter().collect();
            let json = serde_json::json!({"name": architecture.name, "components": components});
            let text = serde_json::to_string_pretty(&json).map_err(|error| {
                ToolError::Input(format!("Failed to serialize component JSON: {error}"))
            })?;
            fs::write(&path, text + "\n").map_err(|error| {
                ToolError::io(format!("Failed to write {}", path.display()), error)
            })?;
        }
        Ok(())
    }

    fn write_class(&self, architecture: &Architecture) -> Result<(), ToolError> {
        if !self.api_design.is_empty() {
            let path = self.output_dir.join("api_design.clsd");
            fs::write(&path, ClassSerializer::serialize(&architecture.api)).map_err(|error| {
                ToolError::io(format!("Failed to write {}", path.display()), error)
            })?;
            let path = self.output_dir.join("api_design.json");
            let text = serde_json::to_string_pretty(&architecture.api).map_err(|error| {
                ToolError::Input(format!("Failed to serialize class JSON: {error}"))
            })?;
            fs::write(&path, text + "\n").map_err(|error| {
                ToolError::io(format!("Failed to write {}", path.display()), error)
            })?;
        }
        Ok(())
    }
}

fn run(args: Args) -> Result<(), ToolError> {
    let component_sources = read_sources(&args.component_design)?;
    let api_sources = read_sources(&args.api_design)?;
    let architecture = adapt_designs(
        component_sources,
        api_sources,
        Library::dir(args.library.clone()),
    )?;
    Reporter::new(true).report("SysML warnings", &architecture.warnings);
    fs::create_dir_all(&args.output_dir).map_err(|error| {
        ToolError::io(
            format!(
                "Failed to create output directory {}",
                args.output_dir.display()
            ),
            error,
        )
    })?;
    args.write_component(&architecture)?;
    args.write_class(&architecture)?;
    Ok(())
}

fn read_sources(inputs: &[PathBuf]) -> Result<Vec<(String, String)>, ToolError> {
    inputs
        .iter()
        .map(|input| {
            let text = fs::read_to_string(input).map_err(|error| {
                ToolError::io(format!("Failed to read {}", input.display()), error)
            })?;
            Ok((input.to_string_lossy().into_owned(), text))
        })
        .collect()
}

fn worker_panic_error(payload: Box<dyn std::any::Any + Send>) -> ToolError {
    let message = payload
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| payload.downcast_ref::<&str>().copied())
        .unwrap_or("non-string panic payload");
    ToolError::Internal(format!("SDK worker panicked: {message}"))
}

fn main() {
    let reporter = Reporter::default();
    let result = std::thread::Builder::new()
        .stack_size(SDK_WORKER_STACK_SIZE)
        .spawn(|| run(Args::parse()))
        .map_err(|error| ToolError::io("Failed to start SDK worker", error))
        .and_then(|worker| worker.join().map_err(worker_panic_error)?);
    let code = match result {
        Ok(()) => reporter.succeed(),
        Err(error) => reporter.tool_error(&error),
    };
    process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_requested_projections_to_one_directory() {
        let root = PathBuf::from(std::env::var("TEST_TMPDIR").unwrap());
        for (case, component, api) in [
            ("component", true, false),
            ("api", false, true),
            ("both", true, true),
        ] {
            let output = root.join(case).join("outputs");
            let source = root.join(format!("{case}.sysml"));
            fs::write(
                &source,
                "private import SCOREArchitectureDefinitions::*; \
                 part def U :> UnitSCORE; part unit : U; \
                 port def API :> InternalApiPortSCORE { ref action call; }",
            )
            .unwrap();
            let args = Args {
                component_design: if component {
                    vec![source.clone()]
                } else {
                    vec![]
                },
                api_design: if api { vec![source.clone()] } else { vec![] },
                library: PathBuf::new(),
                output_dir: output.clone(),
            };
            let architecture = adapt_designs(
                read_sources(&args.component_design).unwrap(),
                read_sources(&args.api_design).unwrap(),
                Library::sources(vec![(
                    "score.sysml".into(),
                    include_str!("score_architecture.sysml").into(),
                )]),
            )
            .unwrap();
            fs::create_dir_all(&output).unwrap();
            args.write_component(&architecture).unwrap();
            args.write_class(&architecture).unwrap();
            for (filename, expected) in [
                ("arch_design.comd", component),
                ("arch_design.json", component),
                ("api_design.clsd", api),
                ("api_design.json", api),
            ] {
                let path = output.join(filename);
                assert_eq!(path.exists(), expected, "{case}: {filename}");
                if expected {
                    let bytes = fs::read(&path).unwrap();
                    assert!(!bytes.is_empty(), "{case}: {filename}");
                    if filename.ends_with(".json") {
                        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                        if filename == "arch_design.json" {
                            assert!(value["components"]
                                .as_object()
                                .unwrap()
                                .contains_key("unit"));
                        } else {
                            assert_eq!(value["entities"][0]["name"], "API");
                        }
                    }
                    fs::remove_file(path).unwrap();
                }
            }
            fs::remove_file(source).unwrap();
            fs::remove_dir(output).unwrap();
            fs::remove_dir(root.join(case)).unwrap();
        }
    }

    #[test]
    fn requires_design_inputs_and_output_directory() {
        use clap::error::{ContextKind, ContextValue, ErrorKind};

        let cases: &[(&[&str], &str)] = &[
            (&["--output-dir", "out"], "--component-design"),
            (&["--component-design", "arch_design.sysml"], "--output-dir"),
            (&["--api-design", "api_design.sysml"], "--output-dir"),
        ];
        for (flags, missing) in cases {
            let error = Args::try_parse_from(
                ["adapter", "--library", "lib"]
                    .into_iter()
                    .chain(flags.iter().copied()),
            )
            .err()
            .unwrap_or_else(|| panic!("Invalid combination was accepted: {flags:?}"));
            assert_eq!(
                error.kind(),
                ErrorKind::MissingRequiredArgument,
                "{flags:?}: {error}"
            );
            let Some(ContextValue::Strings(arguments)) = error.get(ContextKind::InvalidArg) else {
                panic!("Missing argument context for {flags:?}: {error}");
            };
            assert!(
                arguments
                    .iter()
                    .any(|argument| argument.starts_with(*missing)),
                "{flags:?}: expected missing {missing}, got {arguments:?}"
            );
        }
    }
}
