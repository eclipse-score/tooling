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

//! Parsing of one preprocessed diagram into its raw AST.

use clap::ValueEnum;
use diagnostics::{Failure, Finding, SourceLocation, ToFinding};
use log::debug;
use serde::Serialize;
use std::path::PathBuf;
use std::rc::Rc;

use puml_parser::{
    DiagramParser, ErrorLocation, PumlActivityParser, PumlClassParser, PumlComponentParser,
    PumlSequenceParser,
};
use puml_utils::LogLevel;

use crate::source_map::SourceMap;

/// Grammar / diagram type selected with `--diagram-type`.
#[derive(Copy, Clone, ValueEnum, Debug)]
pub enum DiagramType {
    None,
    Activity,
    Component,
    Deployment,
    Class,
    Sequence,
}

#[derive(Debug, Serialize)]
pub enum ParsedDiagram {
    Activity(puml_parser::RawActivityDiagram),
    Component(puml_parser::CompPumlDocument),
    Class(puml_parser::ClassUmlFile),
    Sequence(puml_parser::SeqPumlDocument),
}

/// A kind of diagram with a parser of its own.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum DiagramKind {
    Component,
    Activity,
    Class,
    Sequence,
}

impl DiagramKind {
    /// Order in which `--diagram-type none` tries the kinds.
    const DETECTION_ORDER: [DiagramKind; 4] = [
        DiagramKind::Component,
        DiagramKind::Activity,
        DiagramKind::Class,
        DiagramKind::Sequence,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Component => "Component",
            Self::Activity => "Activity",
            Self::Class => "Class",
            Self::Sequence => "Sequence",
        }
    }

    fn parse(
        self,
        path: &Rc<PathBuf>,
        content: &str,
        log_level: LogLevel,
    ) -> Result<ParsedDiagram, ParseFailure> {
        match self {
            Self::Component => attempt(
                PumlComponentParser,
                path,
                content,
                log_level,
                ParsedDiagram::Component,
            ),
            Self::Activity => attempt(
                PumlActivityParser,
                path,
                content,
                log_level,
                ParsedDiagram::Activity,
            ),
            Self::Class => attempt(
                PumlClassParser,
                path,
                content,
                log_level,
                ParsedDiagram::Class,
            ),
            Self::Sequence => attempt(
                PumlSequenceParser,
                path,
                content,
                log_level,
                ParsedDiagram::Sequence,
            ),
        }
    }
}

impl DiagramType {
    /// The kind to parse as, or `None` to detect it.
    fn kind(self) -> Option<DiagramKind> {
        match self {
            Self::None => None,
            Self::Activity => Some(DiagramKind::Activity),
            Self::Component | Self::Deployment => Some(DiagramKind::Component),
            Self::Class => Some(DiagramKind::Class),
            Self::Sequence => Some(DiagramKind::Sequence),
        }
    }
}

/// A failed parse: the parser's finding and, when it knows, where it stopped
/// (line, column).
struct ParseFailure {
    finding: Finding,
    location: Option<(usize, usize)>,
}

fn attempt<P>(
    mut parser: P,
    path: &Rc<PathBuf>,
    content: &str,
    log_level: LogLevel,
    wrap: fn(P::Output) -> ParsedDiagram,
) -> Result<ParsedDiagram, ParseFailure>
where
    P: DiagramParser,
    P::Error: ErrorLocation + ToFinding,
{
    parser
        .parse_file(path, content, log_level)
        .map(wrap)
        .map_err(|error| ParseFailure {
            location: error.error_location(),
            finding: error.to_finding(),
        })
}

/// Parses `content`, the include-expanded text of the diagram `path`. A
/// failure names the file and line that `source_map` gives for the expanded
/// line.
// lobster-trace: Tools.ArchitectureModelingSyntax
pub fn parse_puml_file(
    path: &Rc<PathBuf>,
    content: &str,
    source_map: &SourceMap,
    log_level: LogLevel,
    diagram_type: DiagramType,
) -> Result<ParsedDiagram, Finding> {
    match diagram_type.kind() {
        Some(kind) => parse_as(kind, path, content, source_map, log_level),
        None => parse_in_order(path, content, source_map, log_level),
    }
}

/// `finding` about the input `file`. A finding without a location is located
/// in `file` and shown with it in front; one with a location already names it.
pub fn naming_file(finding: Finding, file: &str) -> Finding {
    let finding = if finding.locations().is_empty() {
        finding.prefixed(&format!("{file}: "))
    } else {
        finding
    };
    finding.in_file(file)
}

/// Fails the run if `findings` is not empty. A single finding is reported on
/// its own, several under the headline for their `count`.
pub fn fail_on_findings(
    mut findings: Vec<Finding>,
    headline: impl FnOnce(usize) -> String,
) -> Result<(), Failure> {
    match findings.len() {
        0 => Ok(()),
        1 => Err(findings.remove(0).into()),
        count => Err(Failure::Findings {
            headline: headline(count),
            findings,
        }),
    }
}

/// Fails the run if any file did not parse; `findings` holds one per such
/// file.
pub fn fail_on_unparsed(findings: Vec<Finding>) -> Result<(), Failure> {
    fail_on_findings(findings, |count| {
        format!("Parsing FAILED for {count} files:")
    })
}

/// The file and line of the 1-based `line_no` of the expanded text, as far as
/// `source_map` knows them.
fn describe_place(source_map: &SourceMap, line_no: usize) -> String {
    match source_map.locate(line_no) {
        Some((file, line)) => format!("{file}:{line} (expanded line {line_no})"),
        None => format!("line {line_no}"),
    }
}

/// The text of the 1-based `line_no` of `content`.
fn line_text(content: &str, line_no: usize) -> &str {
    content
        .lines()
        .nth(line_no.saturating_sub(1))
        .unwrap_or("<unknown>")
        .trim()
}

/// Where `source_map` places the failing line, if it knows. It has no column:
/// the parser's column is in the expanded line.
fn mapped_place(source_map: &SourceMap, line_no: usize) -> Option<SourceLocation> {
    let (file, line) = source_map.locate(line_no)?;
    Some(SourceLocation::new(file, line))
}

/// The locations of a parser's `finding`, as far as they are in the user's
/// file: the lines of the expanded text mean nothing there, so only the file
/// is kept.
fn without_expanded_lines(finding: Finding, source_map: &SourceMap) -> Finding {
    if source_map.is_identity() {
        finding
    } else {
        finding.at_file_level()
    }
}

/// A parser error in front of which `finding` shows the file of its location:
/// the text of a syntax error does not name it.
fn naming_its_file(finding: Finding) -> Finding {
    match finding.locations().first().map(|place| place.file.clone()) {
        Some(file) => finding.prefixed(&format!("{file}: ")),
        None => finding,
    }
}

/// The finding of `failure`; where `source_map` knows the failing line, it
/// names the line's file and line.
fn located_finding(failure: ParseFailure, content: &str, source_map: &SourceMap) -> Finding {
    let ParseFailure { finding, location } = failure;
    let Some((line_no, _)) = location else {
        return finding;
    };
    let Some(place) = mapped_place(source_map, line_no) else {
        return naming_its_file(without_expanded_lines(finding, source_map));
    };
    Finding::new(
        finding.rule(),
        format!(
            "Failed at {}: {}\n  Error: {finding}",
            describe_place(source_map, line_no),
            line_text(content, line_no),
        ),
    )
    .at(&place)
}

/// Parses as `kind`; a file of another kind is named as such, followed by
/// the `kind` parser's own error.
fn parse_as(
    kind: DiagramKind,
    path: &Rc<PathBuf>,
    content: &str,
    source_map: &SourceMap,
    log_level: LogLevel,
) -> Result<ParsedDiagram, Finding> {
    match kind.parse(path, content, log_level) {
        Ok(parsed) => {
            debug!("Successfully parsed PlantUML document: {}", path.display());
            Ok(parsed)
        }
        Err(failure) => {
            let error = located_finding(failure, content, source_map);
            Err(match detect_other_kind(kind, path, content, log_level) {
                Some(found) => Finding::new(
                    "puml-parser.wrong-diagram-kind",
                    format!(
                        "{}: expected a {} diagram, found a {} diagram\n  {} parser error: {}",
                        path.display(),
                        kind.name(),
                        found.name(),
                        kind.name(),
                        error
                    ),
                )
                .at_all(error.locations()),
                None => error,
            })
        }
    }
}

/// The first kind other than `expected` whose parser accepts the file.
fn detect_other_kind(
    expected: DiagramKind,
    path: &Rc<PathBuf>,
    content: &str,
    log_level: LogLevel,
) -> Option<DiagramKind> {
    DiagramKind::DETECTION_ORDER
        .into_iter()
        .filter(|&kind| kind != expected)
        .find(|kind| kind.parse(path, content, log_level).is_ok())
}

/// Parses as the first kind of [`DiagramKind::DETECTION_ORDER`] that accepts
/// the file; otherwise reports the parsers' errors.
fn parse_in_order(
    path: &Rc<PathBuf>,
    content: &str,
    source_map: &SourceMap,
    log_level: LogLevel,
) -> Result<ParsedDiagram, Finding> {
    let mut failures: Vec<(DiagramKind, ParseFailure)> = Vec::new();

    for kind in DiagramKind::DETECTION_ORDER {
        match kind.parse(path, content, log_level) {
            Ok(parsed) => {
                debug!("Successfully detected as {} diagram", kind.name());
                return Ok(parsed);
            }
            Err(failure) => {
                debug!(
                    "{} parser failed at {:?}: {}",
                    kind.name(),
                    failure.location,
                    failure.finding
                );
                failures.push((kind, failure));
            }
        }
    }

    // The parser that reached the furthest line is the most informative one.
    let best = failures
        .iter()
        .max_by_key(|(_, failure)| failure.location.map_or(0, |(line, _)| line));

    let tried_names: Vec<&str> = failures.iter().map(|(kind, _)| kind.name()).collect();

    let detail = match best {
        Some((kind, failure)) => match failure.location {
            Some((line_no, _col)) => format!(
                "\n  Parsers tried: {}\n  Parser with longest match: {}\n  Failed at {}: {}\n  Error: {}",
                tried_names.join(", "),
                kind.name(),
                describe_place(source_map, line_no),
                line_text(content, line_no),
                failure.finding,
            ),
            None => format!(
                "\n  Parsers tried: {}\n  Parser with longest match: {}\n  Error: {}",
                tried_names.join(", "),
                kind.name(),
                failure.finding,
            ),
        },
        None => String::new(),
    };

    let places = best.map_or_else(Vec::new, |(_, failure)| {
        match failure
            .location
            .and_then(|(line, _)| mapped_place(source_map, line))
        {
            Some(place) => vec![place],
            None => without_expanded_lines(failure.finding.clone(), source_map)
                .locations()
                .to_vec(),
        }
    });

    Err(Finding::new(
        "puml-parser.unrecognized-diagram",
        format!(
            "Failed to parse {} with any available parser{}",
            path.display(),
            detail,
        ),
    )
    .at_all(&places)
    .in_file(&path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use puml_parser::SourceLine;
    use std::path::Path;

    const PARSED_AS: &str = "pkg/main.puml";

    fn failure_at(line: usize, column: usize) -> ParseFailure {
        let place = SourceLocation::new(PARSED_AS, line as u32).with_column(column as u32);
        ParseFailure {
            finding: Finding::new("component-parser.syntax-error", "Pest error: x").at(&place),
            location: Some((line, column)),
        }
    }

    fn included_map() -> SourceMap {
        let origin = |file: &str, line| SourceLine {
            file: Rc::new(PathBuf::from(file)),
            line,
        };
        SourceMap::new(
            Path::new("main.puml"),
            vec![origin("main.puml", 1), origin("frag.puml", 1)],
            |path| format!("pkg/{}", path.display()),
        )
    }

    #[test]
    fn a_failure_in_unexpanded_text_keeps_its_line_and_column() {
        let finding = located_finding(failure_at(2, 4), "a\nb\n", &SourceMap::identity());

        assert_eq!(
            finding.locations(),
            [SourceLocation::new(PARSED_AS, 2).with_column(4)]
        );
        assert!(finding.to_string().starts_with("pkg/main.puml: Pest error"));
    }

    #[test]
    fn a_failure_in_expanded_text_is_placed_at_the_line_it_came_from_without_column() {
        let finding = located_finding(failure_at(2, 4), "a\nb\n", &included_map());

        assert_eq!(
            finding.locations(),
            [SourceLocation::new("pkg/frag.puml", 1)]
        );
        assert!(finding
            .to_string()
            .starts_with("Failed at pkg/frag.puml:1 (expanded line 2): b"));
    }

    #[test]
    fn a_failure_after_the_expanded_text_is_placed_at_its_file_only() {
        let finding = located_finding(failure_at(3, 1), "a\nb\n", &included_map());

        assert_eq!(finding.locations(), [SourceLocation::new(PARSED_AS, 0)]);
        assert!(finding.to_string().starts_with("pkg/main.puml: Pest error"));
    }

    #[test]
    fn a_single_finding_is_not_listed_under_a_headline() {
        let finding = Finding::new("puml-parser.test", "one");

        let failure = fail_on_findings(vec![finding.clone()], |_| "many".into()).unwrap_err();

        assert!(matches!(failure, Failure::Finding(found) if found == finding));
        assert!(fail_on_findings(Vec::new(), |_| "many".into()).is_ok());
    }
}
