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
    env, fs,
    path::{Path, PathBuf},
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

fn check_toolkit() {
    run_command(
        Command::new(input_path("TOOL_PATH"))
            .args(["check", "--strict"])
            .arg(input_path("MODEL_PATH"))
            .arg("--lib")
            .arg(input_path("LIBRARY_PATH"))
            .env_remove("SYSMLV2_LIB_CACHE")
            .env_remove("SYSMLV2_MODEL_DIR"),
    );
}

fn check_adapter() {
    let mut actual = read_json(&input_path("METAMODEL_PATH"));
    normalize_sources(&mut actual);
    assert_json_diff::assert_json_eq!(read_json(&input_path("EXPECTED_PATH")), actual);
}

fn normalize_sources(value: &mut Value) {
    match value {
        Value::Object(properties) => {
            if let Some(location) = properties.get_mut("source_location") {
                normalize_source_filename(location);
            }
            for member in properties.values_mut() {
                normalize_sources(member);
            }
        }
        Value::Array(members) => members.iter_mut().for_each(normalize_sources),
        _ => {}
    }
}

fn normalize_source_filename(location: &mut Value) {
    let filename = Path::new(location["file"].as_str().unwrap())
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    location["file"] = Value::String(filename);
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn model_test() {
    let check_source = env::var_os("MODEL_PATH").is_some();
    let check_metamodel = env::var_os("METAMODEL_PATH").is_some();
    assert!(
        check_source || check_metamodel,
        "No SysML test check configured: set MODEL_PATH or METAMODEL_PATH"
    );
    if check_source {
        check_toolkit();
    }
    if check_metamodel {
        check_adapter();
    }
}
