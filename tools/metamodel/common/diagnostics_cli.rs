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

//! What the command line tools share: the log level flag and the reporter.

mod sarif;

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use diagnostics::{render_report, Failure, Finding, ToolError};

/// The version the tools report, on the command line and in SARIF logs.
/// (Bazel builds have no crate version to take it from.)
pub const TOOL_VERSION: &str = "1.0";

pub const EXIT_SUCCESS: i32 = 0;
/// The input has errors.
pub const EXIT_FINDINGS: i32 = 1;
/// The run broke. Clap uses the same code for bad arguments.
pub const EXIT_TOOL_ERROR: i32 = 2;

#[derive(Copy, Clone, ValueEnum, Debug)]
pub enum CliLogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl CliLogLevel {
    pub fn to_level_filter(self) -> log::LevelFilter {
        match self {
            CliLogLevel::Error => log::LevelFilter::Error,
            CliLogLevel::Warn => log::LevelFilter::Warn,
            CliLogLevel::Info => log::LevelFilter::Info,
            CliLogLevel::Debug => log::LevelFilter::Debug,
            CliLogLevel::Trace => log::LevelFilter::Trace,
        }
    }
}

pub fn init_logging(level: CliLogLevel) {
    env_logger::Builder::new()
        .filter_level(level.to_level_filter())
        .init();
}

/// Writes findings and tool errors to stderr, whatever the log level, and
/// gives the exit code that goes with them. Writes them as SARIF too, if asked.
#[derive(Debug, Default)]
pub struct Reporter {
    warn_on_errors: bool,
    sarif: Option<SarifOutput>,
}

#[derive(Debug)]
struct SarifOutput {
    tool: &'static str,
    path: PathBuf,
}

impl Reporter {
    /// With `warn_on_errors`, errors are reported as warnings and do not fail
    /// the run. The SARIF log lists them as warnings too.
    pub fn new(warn_on_errors: bool) -> Self {
        Self {
            warn_on_errors,
            ..Self::default()
        }
    }

    /// With a `path`, how the run of `tool` ended is also written there as a
    /// SARIF 2.1.0 log. A log that cannot be written is a tool error.
    pub fn with_sarif_output(mut self, tool: &'static str, path: Option<PathBuf>) -> Self {
        self.sarif = path.map(|path| SarifOutput { tool, path });
        self
    }

    /// Ends a run that has nothing to report.
    pub fn succeed(&self) -> i32 {
        self.write_sarif(EXIT_SUCCESS, &[], None)
    }

    /// Reports `findings` as a numbered list under `headline`.
    pub fn report(&self, headline: &str, findings: &[Finding]) -> i32 {
        let code = self.report_to(&mut std::io::stderr(), headline, findings);
        self.write_sarif(code, findings, None)
    }

    /// Reports the failure that stopped the run.
    pub fn fail(&self, failure: &Failure) -> i32 {
        let code = self.fail_to(&mut std::io::stderr(), failure);
        match failure {
            Failure::Finding(finding) => {
                self.write_sarif(code, std::slice::from_ref(finding), None)
            }
            Failure::Findings { findings, .. } => self.write_sarif(code, findings, None),
            Failure::Tool(error) => self.write_sarif(code, &[], Some(error)),
        }
    }

    pub fn tool_error(&self, error: &ToolError) -> i32 {
        // Nothing is left to tell the user if stderr is gone.
        let _ = writeln!(std::io::stderr(), "{error}");
        self.write_sarif(EXIT_TOOL_ERROR, &[], Some(error))
    }

    /// Writes the SARIF file, if one was asked for, and returns `code`.
    fn write_sarif(&self, code: i32, findings: &[Finding], tool_error: Option<&ToolError>) -> i32 {
        let Some(SarifOutput { tool, path }) = &self.sarif else {
            return code;
        };
        let run = sarif::ToolRun {
            tool,
            version: TOOL_VERSION,
            exit_code: code,
            finding_level: if self.warn_on_errors {
                sarif::Level::Warning
            } else {
                sarif::Level::Error
            },
        };
        match write_atomically(path, &sarif::render(&run, findings, tool_error)) {
            Ok(()) => code,
            Err(source) => {
                let context = format!("Failed to write SARIF file {}", path.display());
                // Nothing is left to tell the user if stderr is gone.
                let _ = writeln!(std::io::stderr(), "{}", ToolError::io(context, source));
                EXIT_TOOL_ERROR
            }
        }
    }

    fn report_to(&self, out: &mut impl Write, headline: &str, findings: &[Finding]) -> i32 {
        if findings.is_empty() {
            return EXIT_SUCCESS;
        }
        self.emit(out, &render_report(headline, findings))
    }

    fn fail_to(&self, out: &mut impl Write, failure: &Failure) -> i32 {
        match failure {
            Failure::Finding(finding) => self.emit(out, &finding.to_string()),
            Failure::Findings { headline, findings } => self.report_to(out, headline, findings),
            Failure::Tool(error) => {
                // Nothing is left to tell the user if stderr is gone.
                let _ = writeln!(out, "{error}");
                EXIT_TOOL_ERROR
            }
        }
    }

    /// Prints the text of findings.
    fn emit(&self, out: &mut impl Write, text: &str) -> i32 {
        let prefix = if self.warn_on_errors { "warning: " } else { "" };
        // Nothing is left to tell the user if stderr is gone.
        let _ = writeln!(out, "{prefix}{text}");
        if self.warn_on_errors {
            EXIT_SUCCESS
        } else {
            EXIT_FINDINGS
        }
    }
}

/// Writes `contents` to `path` so that a reader sees the old file or the whole
/// new one, never half of it.
fn write_atomically(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(format!(".{}.tmp", std::process::id()));
    let partial = PathBuf::from(partial);
    std::fs::write(&partial, contents)?;
    let renamed = std::fs::rename(&partial, path);
    if renamed.is_err() {
        // Best effort; the rename error is the one to report.
        let _ = std::fs::remove_file(&partial);
    }
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(reporter: Reporter, findings: &[Finding]) -> (i32, String) {
        let mut out = Vec::new();
        let code = reporter.report_to(&mut out, "Verification FAILED:", findings);
        (code, String::from_utf8(out).expect("utf-8"))
    }

    #[test]
    fn errors_fail_the_run() {
        let (code, text) = run(Reporter::new(false), &[Finding::new("a.b", "broken")]);

        assert_eq!(code, EXIT_FINDINGS);
        assert_eq!(text, "Verification FAILED:\n\n  [1] broken\n");
    }

    #[test]
    fn warn_on_errors_reports_but_succeeds() {
        let (code, text) = run(Reporter::new(true), &[Finding::new("a.b", "broken")]);

        assert_eq!(code, EXIT_SUCCESS);
        assert_eq!(text, "warning: Verification FAILED:\n\n  [1] broken\n");
    }

    #[test]
    fn no_findings_print_nothing() {
        let (code, text) = run(Reporter::new(false), &[]);

        assert_eq!(code, EXIT_SUCCESS);
        assert!(text.is_empty());
    }

    #[test]
    fn several_findings_are_listed_under_their_headline() {
        let mut out = Vec::new();
        let failure = Failure::Findings {
            headline: "FAILED:".to_string(),
            findings: vec![Finding::new("a.b", "first"), Finding::new("a.c", "second")],
        };

        let code = Reporter::new(false).fail_to(&mut out, &failure);

        assert_eq!(code, EXIT_FINDINGS);
        assert_eq!(out, b"FAILED:\n\n  [1] first\n\n  [2] second\n");
    }

    fn sarif_name(name: &str) -> String {
        format!("reporter_{}_{name}.sarif", std::process::id())
    }

    fn sarif_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(sarif_name(name))
    }

    /// The `runs[0]` of the SARIF file, which is removed.
    fn take_run(path: &PathBuf) -> serde_json::Value {
        let log = std::fs::read_to_string(path).expect("a SARIF file");
        std::fs::remove_file(path).expect("removable");
        let mut log: serde_json::Value = serde_json::from_str(&log).expect("JSON");
        log["runs"][0].take()
    }

    #[test]
    fn reported_findings_are_written_as_sarif() {
        let path = sarif_path("report");
        let reporter = Reporter::new(true).with_sarif_output("tool", Some(path.clone()));

        let code = reporter.report("FAILED:", &[Finding::new("a.b", "broken")]);

        let run = take_run(&path);
        assert_eq!(code, EXIT_SUCCESS);
        assert_eq!(run["tool"]["driver"]["name"], "tool");
        assert_eq!(run["tool"]["driver"]["version"], TOOL_VERSION);
        assert_eq!(run["results"][0]["ruleId"], "a.b");
    }

    #[test]
    fn warn_on_errors_changes_the_exit_code_and_the_level() {
        let path = sarif_path("warn");
        let reporter = Reporter::new(true).with_sarif_output("tool", Some(path.clone()));

        reporter.report("FAILED:", &[Finding::new("a.b", "broken")]);

        let run = take_run(&path);
        assert_eq!(run["results"][0]["level"], "warning");
        assert_eq!(run["invocations"][0]["exitCode"], EXIT_SUCCESS);
    }

    #[test]
    fn errors_are_written_at_the_error_level() {
        let path = sarif_path("error_level");
        let reporter = Reporter::new(false).with_sarif_output("tool", Some(path.clone()));

        reporter.report("FAILED:", &[Finding::new("a.b", "broken")]);

        assert_eq!(take_run(&path)["results"][0]["level"], "error");
    }

    #[test]
    fn the_exit_code_is_recorded_in_the_log() {
        let path = sarif_path("exit_code");
        let reporter = Reporter::default().with_sarif_output("tool", Some(path.clone()));

        reporter.report("FAILED:", &[Finding::new("a.b", "broken")]);

        assert_eq!(take_run(&path)["invocations"][0]["exitCode"], EXIT_FINDINGS);
    }

    #[test]
    fn a_new_log_replaces_the_old_one_without_leftovers() {
        let path = sarif_path("replace");
        std::fs::write(&path, "stale").expect("writable");
        let reporter = Reporter::default().with_sarif_output("tool", Some(path.clone()));

        reporter.succeed();

        let siblings = std::fs::read_dir(path.parent().expect("a directory"))
            .expect("readable")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&sarif_name("replace"))
            })
            .count();
        assert_eq!(siblings, 1);
        assert_eq!(
            take_run(&path)["invocations"][0]["executionSuccessful"],
            true
        );
    }

    #[test]
    fn every_finding_of_a_failure_is_written_as_sarif() {
        let path = sarif_path("fail");
        let reporter = Reporter::default().with_sarif_output("tool", Some(path.clone()));
        let failure = Failure::Findings {
            headline: "FAILED:".to_string(),
            findings: vec![Finding::new("a.b", "first"), Finding::new("a.c", "second")],
        };

        let code = reporter.fail(&failure);

        assert_eq!(code, EXIT_FINDINGS);
        assert_eq!(take_run(&path)["results"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn success_is_written_as_an_empty_sarif_run() {
        let path = sarif_path("succeed");
        let reporter = Reporter::default().with_sarif_output("tool", Some(path.clone()));

        assert_eq!(reporter.succeed(), EXIT_SUCCESS);

        let run = take_run(&path);
        assert_eq!(run["results"].as_array().map(Vec::len), Some(0));
        assert_eq!(run["invocations"][0]["executionSuccessful"], true);
    }

    #[test]
    fn a_tool_error_is_written_as_a_failed_invocation() {
        let path = sarif_path("tool_error");
        let reporter = Reporter::default().with_sarif_output("tool", Some(path.clone()));

        let code = reporter.tool_error(&ToolError::Usage("bad flag".to_string()));

        assert_eq!(code, EXIT_TOOL_ERROR);
        assert_eq!(
            take_run(&path)["invocations"][0]["executionSuccessful"],
            false
        );
    }

    #[test]
    fn a_sarif_file_that_cannot_be_written_fails_the_run() {
        let path = sarif_path("missing_dir").join("out.sarif");
        let reporter = Reporter::default().with_sarif_output("tool", Some(path));

        assert_eq!(reporter.succeed(), EXIT_TOOL_ERROR);
    }

    #[test]
    fn a_tool_error_is_not_downgraded() {
        let mut out = Vec::new();
        let failure = Failure::from(ToolError::Usage("bad flag".to_string()));

        let code = Reporter::new(true).fail_to(&mut out, &failure);

        assert_eq!(code, EXIT_TOOL_ERROR);
        assert_eq!(out, b"bad flag\n");
    }
}
