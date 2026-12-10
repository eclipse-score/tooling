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

//! The subset of SARIF 2.1.0 the tools write.

use std::collections::{BTreeMap, BTreeSet};

use diagnostics::{Finding, SourceLocation, ToolError};
use serde::Serialize;

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
/// The base of workspace-relative paths.
const SOURCE_ROOT: &str = "%SRCROOT%";

/// How serious a finding is. `--warn-on-errors` lowers it to a warning.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Level {
    Error,
    Warning,
}

#[derive(Serialize)]
struct Log<'a> {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: [Run<'a>; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run<'a> {
    tool: Tool<'a>,
    invocations: [Invocation; 1],
    column_kind: &'static str,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    original_uri_base_ids: BTreeMap<String, UriBase>,
    results: Vec<ResultEntry>,
}

#[derive(Serialize)]
struct Tool<'a> {
    driver: Driver<'a>,
}

#[derive(Serialize)]
struct Driver<'a> {
    name: &'a str,
    version: &'a str,
    rules: Vec<Rule>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    id: &'static str,
    short_description: Message,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Invocation {
    execution_successful: bool,
    exit_code: i32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_execution_notifications: Vec<Notification>,
}

#[derive(Serialize)]
struct Notification {
    level: Level,
    message: Message,
}

#[derive(Serialize)]
struct Message {
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    markdown: Option<String>,
}

impl Message {
    fn text(text: String) -> Self {
        Self {
            text,
            markdown: None,
        }
    }
}

#[derive(Serialize)]
struct UriBase {
    description: Message,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultEntry {
    rule_id: &'static str,
    rule_index: usize,
    level: Level,
    message: Message,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    locations: Vec<Location>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    related_locations: Vec<Location>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    physical_location: PhysicalLocation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhysicalLocation {
    artifact_location: ArtifactLocation,
    #[serde(skip_serializing_if = "Option::is_none")]
    region: Option<Region>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ArtifactLocation {
    uri: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    uri_base_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    start_line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_column: Option<u32>,
}

/// How a run of a tool ended.
pub(crate) struct ToolRun<'a> {
    pub tool: &'a str,
    pub version: &'a str,
    pub exit_code: i32,
    /// The level of every finding.
    pub finding_level: Level,
}

/// A log of `run` and the `findings` it ended with.
pub(crate) fn render<'a>(
    run: &ToolRun,
    findings: impl IntoIterator<Item = &'a Finding>,
    tool_error: Option<&ToolError>,
) -> String {
    let mut rules: Vec<Rule> = Vec::new();
    let mut bases = BTreeSet::new();
    let results = findings
        .into_iter()
        .map(|finding| {
            let id = finding.rule();
            let rule_index = rules.iter().position(|r| r.id == id).unwrap_or_else(|| {
                rules.push(Rule {
                    id,
                    short_description: Message::text(describe(id)),
                });
                rules.len() - 1
            });
            // The first location is where the result is shown.
            let mut locations = finding
                .locations()
                .iter()
                .filter_map(|place| location(place, &mut bases));
            ResultEntry {
                rule_id: id,
                rule_index,
                level: run.finding_level,
                message: message(finding),
                locations: locations.next().into_iter().collect(),
                related_locations: locations.collect(),
            }
        })
        .collect();
    let notifications = tool_error
        .map(|error| Notification {
            level: Level::Error,
            message: Message::text(error.to_string()),
        })
        .into_iter()
        .collect();

    let log = Log {
        schema: SCHEMA,
        version: "2.1.0",
        runs: [Run {
            tool: Tool {
                driver: Driver {
                    name: run.tool,
                    version: run.version,
                    rules,
                },
            },
            invocations: [Invocation {
                execution_successful: tool_error.is_none(),
                exit_code: run.exit_code,
                tool_execution_notifications: notifications,
            }],
            column_kind: "unicodeCodePoints",
            original_uri_base_ids: bases.into_iter().map(uri_base).collect(),
            results,
        }],
    };
    serde_json::to_string_pretty(&log).expect("a SARIF log has only string keys")
}

/// The headline and the fix as one line; the whole text as Markdown. The
/// display prefix is left out: the rule and the locations say what it does.
fn message(finding: &Finding) -> Message {
    let finding = finding.unprefixed();
    let full = finding.to_string();
    let headline = finding.headline();
    let text = match finding.fix() {
        Some(fix) => format!("{headline} Fix: {fix}"),
        None => headline.clone(),
    };
    Message {
        text,
        markdown: (full != headline).then(|| code_block(&full)),
    }
}

/// `text` in a fenced code block that no line of it can close.
fn code_block(text: &str) -> String {
    let longest_run = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest_run.max(2) + 1);
    format!("{fence}\n{text}\n{fence}")
}

/// A title for a rule id: `class-parser.syntax-error` is
/// "Class parser: syntax error".
fn describe(rule: &str) -> String {
    let words = |part: &str| part.replace('-', " ");
    let (checker, kind) = rule.split_once('.').unwrap_or((rule, ""));
    let mut checker = words(checker);
    if let Some(first) = checker.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if kind.is_empty() {
        checker
    } else {
        format!("{checker}: {}", words(kind))
    }
}

fn uri_base(name: String) -> (String, UriBase) {
    let description = if name == SOURCE_ROOT {
        "The root of the workspace.".to_string()
    } else {
        format!("The Bazel repository {name}.")
    };
    (
        name,
        UriBase {
            description: Message::text(description),
        },
    )
}

/// `None` if `place` names no file. `bases` collects the `uriBaseId`s used.
fn location(place: &SourceLocation, bases: &mut BTreeSet<String>) -> Option<Location> {
    let (file, line) = place.display();
    if file.is_empty() {
        return None;
    }
    let artifact_location = artifact_location(&file);
    bases.extend(artifact_location.uri_base_id.clone());
    Some(Location {
        physical_location: PhysicalLocation {
            artifact_location,
            // Line 0 stands for the file as a whole.
            region: (line > 0).then_some(Region {
                start_line: line,
                start_column: place.column.filter(|&column| column > 0),
            }),
        },
    })
}

fn artifact_location(file: &str) -> ArtifactLocation {
    if file.starts_with('/') {
        return ArtifactLocation {
            uri: format!("file://{}", encode_path(file)),
            uri_base_id: None,
        };
    }
    // Bazel names a file of an external repository `../<repo>/<path>`.
    let (base, path) = file
        .strip_prefix("../")
        .and_then(|rest| rest.split_once('/'))
        .unwrap_or((SOURCE_ROOT, file));
    ArtifactLocation {
        uri: encode_path(path),
        uri_base_id: Some(base.to_string()),
    }
}

/// Percent-encodes what may not stand in the path of a URI.
fn encode_path(path: &str) -> String {
    path.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use diagnostics::ErrorBuilder;
    use serde_json::{json, Value};

    use super::*;

    fn run(exit_code: i32) -> ToolRun<'static> {
        ToolRun {
            tool: "some_cli",
            version: "1.0",
            exit_code,
            finding_level: Level::Error,
        }
    }

    fn log(findings: &[Finding], tool_error: Option<&ToolError>) -> Value {
        let text = render(&run(1), findings, tool_error);
        serde_json::from_str(&text).expect("json")
    }

    fn uri_of(file: &str) -> Value {
        let finding = Finding::new("a.b", "broken").at(&SourceLocation::new(file, 1));
        let log = log(&[finding], None);
        log["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"].clone()
    }

    #[test]
    fn a_finding_becomes_a_result() {
        let finding = ErrorBuilder::new("checker.kind")
            .category("Design")
            .title("something is wrong")
            .fix("change it")
            .at(&SourceLocation::new("pkg/a.puml", 3).with_column(7))
            .at(&SourceLocation::new("pkg/b.puml", 0))
            .build();

        assert_eq!(
            log(&[finding], None),
            json!({
                "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
                "version": "2.1.0",
                "runs": [{
                    "tool": {"driver": {
                        "name": "some_cli",
                        "version": "1.0",
                        "rules": [{
                            "id": "checker.kind",
                            "shortDescription": {"text": "Checker: kind"}
                        }]
                    }},
                    "invocations": [{"executionSuccessful": true, "exitCode": 1}],
                    "columnKind": "unicodeCodePoints",
                    "originalUriBaseIds": {
                        "%SRCROOT%": {"description": {"text": "The root of the workspace."}}
                    },
                    "results": [{
                        "ruleId": "checker.kind",
                        "ruleIndex": 0,
                        "level": "error",
                        "message": {
                            "text": "[Design] Something is wrong. Fix: Change it.",
                            "markdown": "```\n[Design] Something is wrong.\n  Fix : Change it.\n```"
                        },
                        "locations": [{"physicalLocation": {
                            "artifactLocation": {"uri": "pkg/a.puml", "uriBaseId": "%SRCROOT%"},
                            "region": {"startLine": 3, "startColumn": 7}
                        }}],
                        "relatedLocations": [{"physicalLocation": {
                            "artifactLocation": {"uri": "pkg/b.puml", "uriBaseId": "%SRCROOT%"}
                        }}]
                    }]
                }]
            })
        );
    }

    #[test]
    fn a_one_line_message_has_no_markdown() {
        let log = log(&[Finding::new("a.b", "broken")], None);

        assert_eq!(
            log["runs"][0]["results"][0]["message"],
            json!({"text": "broken"})
        );
    }

    #[test]
    fn each_rule_is_listed_once() {
        let findings = [
            Finding::new("a.b", "first"),
            Finding::new("a.c", "second"),
            Finding::new("a.b", "third"),
        ];

        let log = log(&findings, None);
        let run = &log["runs"][0];

        assert_eq!(
            run["tool"]["driver"]["rules"],
            json!([
                {"id": "a.b", "shortDescription": {"text": "A: b"}},
                {"id": "a.c", "shortDescription": {"text": "A: c"}}
            ])
        );
        assert_eq!(run["results"][2]["ruleIndex"], 0);
    }

    #[test]
    fn a_rule_is_described_by_its_id() {
        assert_eq!(
            describe("class-resolver.name-of-aliased-element"),
            "Class resolver: name of aliased element"
        );
    }

    #[test]
    fn a_finding_without_location_has_none() {
        let log = log(&[Finding::new("a.b", "broken")], None);

        assert_eq!(log["runs"][0]["results"][0].get("locations"), None);
    }

    #[test]
    fn the_level_of_the_run_is_the_level_of_every_result() {
        let run = ToolRun {
            finding_level: Level::Warning,
            ..run(0)
        };

        let log: Value =
            serde_json::from_str(&render(&run, &[Finding::new("a.b", "broken")], None))
                .expect("json");

        assert_eq!(log["runs"][0]["results"][0]["level"], "warning");
    }

    #[test]
    fn the_display_prefix_is_not_part_of_the_message() {
        let finding = ErrorBuilder::new("a.b")
            .category("Design")
            .title("broken")
            .field("name", "x")
            .build()
            .prefixed("in a.puml: ");

        let log = log(&[finding], None);

        assert_eq!(
            log["runs"][0]["results"][0]["message"],
            json!({
                "text": "[Design] Broken.",
                "markdown": "```\n[Design] Broken.\n  Name : x\n```"
            })
        );
    }

    #[test]
    fn the_markdown_fence_is_longer_than_any_backtick_run_of_the_text() {
        assert_eq!(code_block("a ```b``` c"), "````\na ```b``` c\n````");
        assert_eq!(code_block("plain"), "```\nplain\n```");
    }

    #[test]
    fn a_column_of_zero_is_left_out() {
        let finding =
            Finding::new("a.b", "broken").at(&SourceLocation::new("a.puml", 4).with_column(0));

        let log = log(&[finding], None);

        assert_eq!(
            log["runs"][0]["results"][0]["locations"][0]["physicalLocation"]["region"],
            json!({"startLine": 4})
        );
    }

    #[test]
    fn a_tool_error_marks_the_run_as_failed() {
        let error = ToolError::Usage("bad flag".to_string());

        let log: Value = serde_json::from_str(&render(&run(2), &[], Some(&error))).expect("json");

        assert_eq!(log["runs"][0]["results"], json!([]));
        assert_eq!(
            log["runs"][0]["invocations"],
            json!([{
                "executionSuccessful": false,
                "exitCode": 2,
                "toolExecutionNotifications": [
                    {"level": "error", "message": {"text": "bad flag"}}
                ]
            }])
        );
    }

    #[test]
    fn an_external_repository_is_its_own_base() {
        let finding =
            Finding::new("a.b", "broken").at(&SourceLocation::new("../other_repo+/pkg/a.puml", 1));

        let log = log(&[finding], None);

        let run = &log["runs"][0];
        assert_eq!(
            run["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"],
            json!({"uri": "pkg/a.puml", "uriBaseId": "other_repo+"})
        );
        assert_eq!(
            run["originalUriBaseIds"],
            json!({"other_repo+": {"description": {"text": "The Bazel repository other_repo+."}}})
        );
    }

    #[test]
    fn an_absolute_path_is_a_file_uri() {
        assert_eq!(
            uri_of("/somewhere/a.puml"),
            json!({"uri": "file:///somewhere/a.puml"})
        );
    }

    #[test]
    fn paths_are_percent_encoded() {
        assert_eq!(uri_of("a b/ü:#.puml")["uri"], "a%20b/%C3%BC%3A%23.puml");
    }
}
