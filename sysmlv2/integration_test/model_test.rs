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

use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

fn input_path(variable: &str) -> PathBuf {
    let base = match env::var("TEST_SRCDIR") {
        Ok(directory) => PathBuf::from(directory).join(env::var("TEST_WORKSPACE").unwrap()),
        Err(env::VarError::NotPresent) => env::current_dir().unwrap(),
        Err(error) => panic!("Invalid TEST_SRCDIR: {error}"),
    };
    base.join(env::var(variable).unwrap())
}

fn run_command(command: &mut Command) {
    let result = command
        .output()
        .unwrap_or_else(|error| panic!("Failed to execute {command:?}: {error}"));
    assert!(
        result.status.success(),
        "CLI {command:?} failed ({}):\n{}\n{}",
        result.status,
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
}

fn run_tool(tool: &Path, library: &Path, output: &Path, arguments: &[&str]) {
    run_command(
        Command::new(tool)
            .args(arguments)
            .arg("--lib")
            .arg(library)
            .current_dir(output)
            .env_remove("SYSMLV2_LIB_CACHE")
            .env_remove("SYSMLV2_MODEL_DIR"),
    );
}

fn check_adapter(output: &Path) {
    run_command(
        Command::new(input_path("ADAPTER_PATH"))
            .args([
                "--input",
                "model.json",
                "--library",
                "library.json",
                "--output",
                "architecture.comd",
                "--json-output",
                "architecture.json",
            ])
            .current_dir(output),
    );
    assert_json_diff::assert_json_eq!(
        read_json(&input_path("EXPECTED_ARCHITECTURE_PATH")),
        read_json(&output.join("architecture.json"))
    );
    fs::write(
        output.join("validation_inputs.json"),
        serde_json::to_vec(&serde_json::json!({"component_diagrams": ["architecture.comd"]}))
            .unwrap(),
    )
    .unwrap();
    run_command(
        Command::new(input_path("VALIDATOR_PATH"))
            .args([
                "--profile",
                "architectural-design",
                "--inputs",
                "validation_inputs.json",
            ])
            .current_dir(output),
    );
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn is_id_property(key: &str) -> bool {
    matches!(
        key,
        "@id" | "elementId" | "memberElementId" | "ownedMemberElementId"
    )
}

fn normalize_model_ids(model: &mut Value) {
    let identifiers: HashMap<String, String> = model
        .as_array()
        .expect("Model must be a JSON array")
        .iter()
        .enumerate()
        .map(|(index, element)| {
            (
                element["@id"]
                    .as_str()
                    .expect("Model @id must be a string")
                    .to_owned(),
                format!("model-{index}"),
            )
        })
        .collect();

    fn normalize(value: &mut Value, identifiers: &HashMap<String, String>) {
        match value {
            Value::Object(properties) => {
                for (key, item) in properties {
                    if is_id_property(key) {
                        if let Some(replacement) = item.as_str().and_then(|id| identifiers.get(id))
                        {
                            *item = Value::String(replacement.clone());
                        }
                    } else {
                        normalize(item, identifiers);
                    }
                }
            }
            Value::Array(items) => items
                .iter_mut()
                .for_each(|item| normalize(item, identifiers)),
            _ => {}
        }
    }

    // Model IDs depend on source paths; library reference IDs remain unchanged.
    normalize(model, &identifiers);
}

fn check_references(value: &Value, identifiers: &HashSet<&str>) {
    match value {
        Value::Object(properties) => {
            for (key, item) in properties {
                if is_id_property(key) && !item.is_null() {
                    assert!(
                        identifiers.contains(item.as_str().expect("Element ID must be a string")),
                        "Missing ID in {key}: {item}"
                    );
                }
                check_references(item, identifiers);
            }
        }
        Value::Array(items) => items
            .iter()
            .for_each(|item| check_references(item, identifiers)),
        _ => {}
    }
}

fn update_golden(normalized: &Value) {
    let workspace = fs::canonicalize(env::var("BUILD_WORKSPACE_DIRECTORY").unwrap()).unwrap();
    let relative = PathBuf::from(env::var("EXPECTED_PATH").unwrap());
    assert!(
        relative
            .components()
            .all(|component| matches!(component, Component::Normal(_))),
        "Expected path must be workspace-relative"
    );
    let expected = fs::canonicalize(workspace.join(relative)).unwrap();
    assert!(
        expected.starts_with(&workspace),
        "Expected file must be inside the workspace"
    );
    fs::write(
        &expected,
        format!("{}\n", serde_json::to_string_pretty(normalized).unwrap()),
    )
    .unwrap();
    println!("Updated {}", expected.display());
}

/// Checks full model output against the case's golden JSON and resolves its ID references.
fn model_output_and_library_references(updating: bool) {
    let tool = input_path("TOOL_PATH");
    let library = input_path("LIBRARY_PATH");
    let license = fs::read_to_string(library.join("LICENSE")).unwrap();
    assert!(license.contains("Eclipse Public License - v 2.0"));
    let model_path = input_path("MODEL_PATH");
    let snapshot = library.parent().unwrap().join("prepared");
    assert!(
        fs::read_dir(&snapshot)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .any(|path| path
                .extension()
                .is_some_and(|extension| extension == "prepared")),
        "Missing prepared library snapshot: {}",
        snapshot.display()
    );
    let output = match env::var("TEST_TMPDIR") {
        Ok(directory) => PathBuf::from(directory).join("model"),
        Err(env::VarError::NotPresent) => {
            env::temp_dir().join(format!("sysmlv2-model-{}", std::process::id()))
        }
        Err(error) => panic!("Invalid TEST_TMPDIR: {error}"),
    };
    fs::create_dir(&output).unwrap();
    let source = model_path.to_str().unwrap();

    run_tool(&tool, &library, &output, &["check", "--strict", source]);
    run_tool(
        &tool,
        &library,
        &output,
        &["convert", source, "--to", "full-json", "-o", "model.json"],
    );
    let model = read_json(&output.join("model.json"));
    // Normalize only the comparison copy; reference checks use the original IDs.
    let mut normalized = model.clone();
    normalize_model_ids(&mut normalized);
    if !updating {
        assert_json_diff::assert_json_eq!(read_json(&input_path("EXPECTED_PATH")), normalized);
    }

    // Library definitions are exported separately because model JSON only references them.
    run_tool(
        &tool,
        &library,
        &output,
        &[
            "convert",
            "--library",
            "--to",
            "compact-json",
            "-o",
            "library.json",
        ],
    );
    let library_json = read_json(&output.join("library.json"));
    let identifiers: HashSet<&str> = model
        .as_array()
        .unwrap()
        .iter()
        .chain(library_json.as_array().unwrap())
        .map(|node| node["@id"].as_str().unwrap())
        .collect();
    check_references(&model, &identifiers);
    if env::var_os("ADAPTER_PATH").is_some() {
        check_adapter(&output);
    }
    if updating {
        update_golden(&normalized);
    }
    fs::remove_dir_all(&output).unwrap();
}

fn main() {
    let mut updating = false;
    for argument in env::args().skip(1) {
        match argument.as_str() {
            "--update" if !updating => updating = true,
            _ => panic!("Unexpected argument: {argument}. Usage: model_test [--update]"),
        }
    }
    assert!(
        !updating || env::var_os("BUILD_WORKSPACE_DIRECTORY").is_some(),
        "--update requires bazel run"
    );
    model_output_and_library_references(updating);
}
