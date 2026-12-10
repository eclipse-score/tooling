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

use std::fs;

use diagnostics::{render_list, ToolError};
use diagnostics_cli::Reporter;
use validation::{Profile, ProfileRun};

/// Writes the report file, reports the findings and returns the exit code.
pub fn finish_profile_validation(
    output_path: Option<&str>,
    reporter: &Reporter,
    profile: Profile,
    profile_run: &ProfileRun,
) -> Result<i32, ToolError> {
    if !profile_run.ran_validator && profile_run.result.is_empty() {
        log::info!(
            "Skipping validation profile {}: no selected validators have their required inputs.",
            profile.as_str()
        );
        write_skipped_log(output_path, profile)?;
        return Ok(reporter.succeed());
    }

    if let Some(path) = output_path {
        write_log(path, profile_run)?;
    }
    let failures = &profile_run.result.failures;
    let headline = format!("Verification FAILED ({} error(s)):", failures.len());
    Ok(reporter.report(&headline, failures))
}

fn write_skipped_log(path: Option<&str>, profile: Profile) -> Result<(), ToolError> {
    if let Some(path) = path {
        let content = format!(
            "SKIPPED\n\nNo validators ran for profile {}: required inputs were not present.\n",
            profile.as_str()
        );
        write_output(path, content)?;
    }
    Ok(())
}

fn write_log(path: &str, profile_run: &ProfileRun) -> Result<(), ToolError> {
    let result = &profile_run.result;
    let content = if result.is_empty() {
        if result.diagnostics.is_empty() {
            "PASS\n".to_string()
        } else {
            let mut output = "PASS\n\n".to_string();
            output.push_str("\n--- Diagnostic Information ---\n\n");
            output.push_str(&result.diagnostics.render());
            output
        }
    } else {
        let mut output = format!(
            "FAILED ({} error(s)):\n\n{}\n\n",
            result.failures.len(),
            render_list(&result.failures, "")
        );
        if !result.diagnostics.is_empty() {
            output.push_str("\n--- Diagnostic Information ---\n\n");
            output.push_str(&result.diagnostics.render());
        }
        output
    };
    write_output(path, content)
}

fn write_output(path: &str, content: String) -> Result<(), ToolError> {
    fs::write(path, content)
        .map_err(|e| ToolError::io(format!("Failed to write output file {path}"), e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use diagnostics_cli::{EXIT_FINDINGS, EXIT_SUCCESS};
    use validation::{Finding, ValidationResult};

    #[test]
    fn skips_when_no_validator_ran_and_result_is_empty() {
        let profile_run = ProfileRun {
            ran_validator: false,
            result: ValidationResult::default(),
        };

        let code = finish_profile_validation(
            None,
            &Reporter::default(),
            Profile::ArchitecturalDesign,
            &profile_run,
        );

        assert_eq!(code.unwrap(), EXIT_SUCCESS);
    }

    #[test]
    fn reports_failure_when_no_validator_ran_but_read_model_failed() {
        let mut validation_result = ValidationResult::default();
        validation_result.add_failure(Finding::new("test.rule", "read model failed"));
        let profile_run = ProfileRun {
            ran_validator: false,
            result: validation_result,
        };

        let code = finish_profile_validation(
            None,
            &Reporter::default(),
            Profile::ArchitecturalDesign,
            &profile_run,
        );

        assert_eq!(code.unwrap(), EXIT_FINDINGS);
    }

    #[test]
    fn a_skipped_profile_still_writes_sarif() {
        let path = std::env::temp_dir().join(format!("skipped_{}.sarif", std::process::id()));
        let reporter = Reporter::default().with_sarif_output("validation_cli", Some(path.clone()));
        let profile_run = ProfileRun {
            ran_validator: false,
            result: ValidationResult::default(),
        };

        let code =
            finish_profile_validation(None, &reporter, Profile::ArchitecturalDesign, &profile_run);

        let log = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(code.unwrap(), EXIT_SUCCESS);
        assert!(log.contains("\"results\": []"), "{log}");
    }
}
