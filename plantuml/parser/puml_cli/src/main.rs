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

mod fta;
mod inputs;
mod parsing;
mod resolving;
mod sinks;
mod source_map;

use clap::{ArgGroup, Parser};
use diagnostics::{Failure, Finding, ToolError};
use diagnostics_cli::{init_logging, CliLogLevel, Reporter};
use log::debug;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use puml_parser::{Preprocessor, SourceLine};
use puml_utils::LogLevel;

use crate::fta::{check_fta, run_fta};
use crate::inputs::{
    collect_include_files, collect_input_files, output_naming_path, output_source_path,
    require_one_per_file_or_none, validate_output_stem, validate_source_name,
    validate_trlc_package,
};
use crate::parsing::{fail_on_unparsed, naming_file, parse_puml_file, DiagramType, ParsedDiagram};
use crate::resolving::resolve_parsed_diagrams;
use crate::sinks::{create_output_dir, DiagramOutput, FbsSink, OutputSink, PublicApiSink};
use crate::source_map::SourceMap;

/// The parsers' name for the `--log-level` value.
fn parser_log_level(level: CliLogLevel) -> LogLevel {
    match level {
        CliLogLevel::Error => LogLevel::Error,
        CliLogLevel::Warn => LogLevel::Warn,
        CliLogLevel::Info => LogLevel::Info,
        CliLogLevel::Debug => LogLevel::Debug,
        CliLogLevel::Trace => LogLevel::Trace,
    }
}

/// PlantUML parser CLI tool
#[derive(Parser, Debug)]
#[command(name = "puml_parser_cli")]
#[command(version = diagnostics_cli::TOOL_VERSION)]
#[command(about = "Parse and analyze PlantUML component diagrams", long_about = None)]
#[command(group(
    ArgGroup::new("input")
        .required(true)
        .multiple(true)
        .args(&["file", "folders"]),
))]
struct Args {
    /// One or more PUML files to parse (can be repeated)
    #[arg(long)]
    file: Vec<String>,

    /// Folder containing PUML files
    #[arg(long)]
    folders: Option<String>,

    /// Log level: error, warn, info, debug, trace
    #[arg(long, value_enum, default_value = "warn")]
    log_level: CliLogLevel,

    /// Specify Grammar / Diagram type explicitly
    #[arg(long, value_enum, default_value = "none")]
    diagram_type: DiagramType,

    /// Output directory for generated FlatBuffers binary files.
    /// When omitted, no FlatBuffers files are written.
    #[arg(long)]
    fbs_output_dir: Option<String>,

    /// Output file for the generated public API TRLC (optional).
    /// When set, it holds the ``ApiMethod`` records of the public methods and
    /// free functions of all input class diagrams (see ``--api-package``);
    /// any other diagram kind among the inputs is an error.
    #[arg(long, requires = "api_package")]
    api_output_file: Option<String>,

    /// TRLC package name of the ``--api-output-file``; a TRLC identifier.
    /// Required together with ``--api-output-file``.
    #[arg(long, requires = "api_output_file")]
    api_package: Option<String>,

    /// Output directory for Fault-Tree-Analysis artifacts (optional).
    /// When set, every input diagram is treated as an FTA and
    /// ``fta_events.trlc`` (the generated ``RootCause`` records; see
    /// ``--fta-package``) and ``fault_trees.json`` (what each diagram
    /// draws) are written to this directory.  No
    /// FlatBuffers / component processing is performed in this mode.
    #[arg(
        long,
        conflicts_with_all = [
            "fbs_output_dir", "api_output_file", "output_stem",
            "include_file", "include_source_name",
        ]
    )]
    fta_output_dir: Option<String>,

    /// TRLC package name for the generated ``fta_events.trlc`` stub file; a
    /// TRLC identifier. Required together with ``--fta-output-dir``.
    #[arg(long)]
    fta_package: Option<String>,

    /// Validate the FTA diagrams strictly and write nothing: a duplicate alias,
    /// a ``$RootCause`` or ``$TransferInGate`` that does not connect to any
    /// ``$FailureMode`` is an error (all findings are reported together)
    /// instead of a warning. Every input diagram is treated as an FTA.
    #[arg(
        long,
        conflicts_with_all = [
            "fta_output_dir", "fta_package", "fbs_output_dir", "api_output_file",
            "output_stem", "include_file", "include_source_name",
        ]
    )]
    fta_check: bool,

    /// Deprecated and ignored: no idmap files are written. Cross-diagram links
    /// come from `diagram_links.json` (`validation_cli --links-output`).
    /// Removed in the next major release.
    #[arg(long)]
    idmap_output_dir: Option<String>,

    /// Workspace-relative source path embedded in outputs and findings, one per
    /// `--file` (same order); omit entirely or give exactly one per `--file`.
    /// Not combinable with `--folders`. Must be relative.
    #[arg(long, conflicts_with = "folders")]
    source_name: Vec<String>,

    /// File stem for every output file, one per `--file` (same order), instead
    /// of each input's own stem; omit entirely or give exactly one per
    /// `--file`. Not combinable with `--folders` or `--fta-output-dir`. Must be
    /// a single path component.
    #[arg(long, conflicts_with = "folders")]
    output_stem: Vec<String>,

    /// Files that `!include` directives of the diagrams may name besides the
    /// diagrams themselves (can be repeated). They are never parsed as
    /// diagrams of their own and yield no output. A directive's path is
    /// relative to the directory of the file holding it. Not combinable with
    /// `--fta-output-dir`.
    #[arg(long)]
    include_file: Vec<String>,

    /// Workspace-relative source path embedded in source locations, one per
    /// `--include-file` (same order); omit entirely or give exactly one per
    /// `--include-file`. Must be relative. With `--source-name` as well, a
    /// diagram must not include a file of another repository (source path
    /// `../<repo>/...`).
    #[arg(long)]
    include_source_name: Vec<String>,

    /// Write the findings to this file as SARIF 2.1.0, also when the run
    /// succeeds or fails with a tool error.
    #[arg(long)]
    sarif_output: Option<PathBuf>,
}

fn main() {
    let args = Args::parse();
    init_logging(args.log_level);
    std::process::exit(run(&args));
}

/// Returns the exit code.
fn run(args: &Args) -> i32 {
    for warning in deprecation_warnings(args) {
        log::warn!("{warning}");
    }
    let reporter = Reporter::default().with_sarif_output("puml_cli", args.sarif_output.clone());
    match execute(args, parser_log_level(args.log_level)) {
        Ok(()) => reporter.succeed(),
        Err(failure) => reporter.fail(&failure),
    }
}

fn deprecation_warnings(args: &Args) -> Vec<&'static str> {
    let mut warnings = Vec::new();
    if args.idmap_output_dir.is_some() {
        warnings.push(
            "--idmap-output-dir is deprecated and ignored: no idmap files are written. \
             Cross-diagram links come from diagram_links.json \
             (validation_cli --links-output). The flag is removed in the next major release.",
        );
    }
    warnings
}

fn execute(args: &Args, log_level: LogLevel) -> Result<(), Failure> {
    if args.fta_check {
        return check_fta(args, log_level);
    }
    if let Some(dir) = &args.fta_output_dir {
        // FTA mode short-circuits the normal output passes.
        let Some(fta_package) = &args.fta_package else {
            return Err(ToolError::Usage(
                "--fta-package is required together with --fta-output-dir".to_string(),
            )
            .into());
        };
        validate_trlc_package("fta-package", fta_package)?;
        return run_fta(args, dir, fta_package, log_level);
    }

    if args.fta_package.is_some() {
        return Err(ToolError::Usage("--fta-package requires --fta-output-dir".to_string()).into());
    }

    for name in &args.source_name {
        validate_source_name("source-name", name)?;
    }
    for name in &args.include_source_name {
        validate_source_name("include-source-name", name)?;
    }
    for stem in &args.output_stem {
        validate_output_stem(stem)?;
    }

    let mut sinks = build_sinks(args, log_level)?;
    let (inputs, parsed) = load_diagrams(args, log_level, &mut sinks)?;

    debug!("Resolving {} diagram(s)", parsed.len());
    let source_files: Vec<String> = inputs.iter().map(|d| d.source_file.clone()).collect();
    let resolved_diagrams =
        resolve_parsed_diagrams(&source_files, &parsed).map_err(|failure| match failure {
            Failure::Finding(finding) => finding.prefixed("Resolve error: ").into(),
            other => other,
        })?;

    for (input, resolved) in inputs.iter().zip(&resolved_diagrams) {
        debug!(
            "Successfully resolved PlantUML document: {}",
            input.source_file
        );
        let output = DiagramOutput {
            naming_path: &input.naming_path,
            source_file: &input.source_file,
            diagram_name: input.diagram_name.as_deref(),
            resolved,
        };
        for sink in sinks.iter_mut() {
            sink.write(&output)?;
        }
    }
    for sink in sinks.iter_mut() {
        sink.finish()?;
    }

    debug!("Parsing completed");
    Ok(())
}

/// The sink of every output flag that is set.
fn build_sinks(args: &Args, log_level: LogLevel) -> Result<Vec<Box<dyn OutputSink>>, Failure> {
    let mut sinks: Vec<Box<dyn OutputSink>> = Vec::new();

    if let Some(dir) = &args.fbs_output_dir {
        let emit_debug_json = log_level.to_level_filter() >= log::LevelFilter::Debug;
        sinks.push(Box::new(FbsSink::new(
            create_output_dir(dir)?,
            emit_debug_json,
        )));
    }
    if let (Some(file), Some(package)) = (&args.api_output_file, &args.api_package) {
        validate_trlc_package("api-package", package)?;
        sinks.push(Box::new(PublicApiSink::new(
            PathBuf::from(file),
            package.clone(),
        )));
    }

    Ok(sinks)
}

/// What the outputs need to know about an input besides its resolved model.
struct InputDiagram {
    /// Path whose file stem names the output files.
    naming_path: PathBuf,
    /// Source path embedded in the outputs.
    source_file: String,
    /// The `@startuml <name>` of a component diagram; the resolver drops it.
    diagram_name: Option<String>,
}

/// Collects, preprocesses and parses the input files, showing each parsed
/// diagram to `sinks`. Both results hold one entry per input, in input order.
/// A file that does not parse fails the run after all others were tried.
fn load_diagrams(
    args: &Args,
    log_level: LogLevel,
    sinks: &mut [Box<dyn OutputSink>],
) -> Result<(Vec<InputDiagram>, Vec<ParsedDiagram>), Failure> {
    let file_list = collect_input_files(&args.file, args.folders.as_deref())?;

    if file_list.is_empty() {
        return Err(ToolError::Usage("No valid PUML files found.".to_string()).into());
    }
    require_one_per_file_or_none(
        &args.source_name,
        file_list.len(),
        "source-name",
        "input file",
    )?;
    require_one_per_file_or_none(
        &args.output_stem,
        file_list.len(),
        "output-stem",
        "input file",
    )?;
    debug!("Collected {} puml files.", file_list.len());

    let include_files = collect_include_files(&args.include_file, &file_list)?;
    require_one_per_file_or_none(
        &args.include_source_name,
        include_files.len(),
        "include-source-name",
        "include file",
    )?;
    let include_set: HashSet<Rc<PathBuf>> = include_files.iter().map(Rc::clone).collect();

    // Names of the files in messages and source locations.
    let mut names: HashMap<&Path, String> = HashMap::new();
    for (i, path) in file_list.iter().enumerate() {
        let source_name = args.source_name.get(i).map(String::as_str);
        let (_, source_path) = output_source_path(source_name, path);
        names.insert(path.as_path(), source_path.to_string_lossy().into_owned());
    }
    for (path, name) in include_files.iter().zip(&args.include_source_name) {
        names.insert(path.as_path(), name.clone());
    }
    let name_of = |file: &Path| {
        names
            .get(file)
            .cloned()
            .unwrap_or_else(|| file.to_string_lossy().into_owned())
    };

    // Repositories are told apart by source names only.
    let check_repos = !args.source_name.is_empty() && !args.include_source_name.is_empty();
    if !check_repos && !include_files.is_empty() {
        debug!("Cross-repository !include check skipped: needs --source-name and --include-source-name");
    }

    debug!("Parsing started");
    let mut preprocessor = Preprocessor::new();
    let mut inputs = Vec::with_capacity(file_list.len());
    let mut parsed_diagrams = Vec::with_capacity(file_list.len());
    let mut unparsed = Vec::new();
    for (i, path) in file_list.iter().enumerate() {
        // Per file: `!include_once` is scoped to one diagram.
        let content = match preprocessor.preprocess_with_includes(path, &include_set, log_level) {
            Ok(content) => content,
            Err(error) => {
                unparsed.push(naming_file(error.finding(&name_of), &name_of(path)));
                continue;
            }
        };
        if let Some(finding) = check_repos
            .then(|| cross_repo_include(&name_of(path), content.origins.as_deref(), &name_of))
            .flatten()
        {
            unparsed.push(finding);
            continue;
        }
        // Parsers only stamp `source_path` into `SourceLocation`s, so a path
        // built from `source_file` suffices.
        let output_stem = args.output_stem.get(i).map(String::as_str);
        let source_name = args.source_name.get(i).map(String::as_str);
        let naming_path = output_naming_path(output_stem, path).into_owned();
        let (source_file, source_path) = output_source_path(source_name, path);

        let parser_file = source_path.to_string_lossy().into_owned();
        let source_map = match content.origins {
            Some(origins) => SourceMap::new(path, origins, name_of),
            None => SourceMap::identity(),
        };

        let mut parsed = match parse_puml_file(
            &source_path,
            &content.text,
            &source_map,
            log_level,
            args.diagram_type,
        ) {
            Ok(parsed) => parsed,
            Err(finding) => {
                unparsed.push(naming_file(finding, &parser_file));
                continue;
            }
        };
        source_map
            .apply(&mut parsed, &parser_file)
            .map_err(|e| ToolError::Internal(format!("failed to map source locations: {e}")))?;
        for sink in sinks.iter_mut() {
            sink.parsed(&naming_path, &parsed)?;
        }

        let diagram_name = match &parsed {
            ParsedDiagram::Component(doc) => doc.name.clone(),
            _ => None,
        };
        inputs.push(InputDiagram {
            naming_path,
            source_file,
            diagram_name,
        });
        parsed_diagrams.push(parsed);
    }
    fail_on_unparsed(unparsed)?;
    Ok((inputs, parsed_diagrams))
}

/// Repository of a source path: `<repo>` for `../<repo>/...`, else "" (own).
fn source_repo(name: &str) -> &str {
    name.strip_prefix("../")
        .and_then(|rest| rest.split_once('/'))
        .map_or("", |(repo, _)| repo)
}

/// A finding if `diagram` includes a file of another repository: staging
/// places each repository's files in its own tree, so the path would not resolve.
fn cross_repo_include(
    diagram: &str,
    origins: Option<&[SourceLine]>,
    name_of: &dyn Fn(&Path) -> String,
) -> Option<Finding> {
    let repo = source_repo(diagram);
    let included = origins?
        .iter()
        .map(|origin| name_of(&origin.file))
        .find(|name| source_repo(name) != repo)?;
    Some(
        Finding::new(
            "puml-preprocessor.cross-repo-include",
            format!(
                "{diagram}: !include of {included} crosses repositories; move the fragment \
                 into the repository of the diagram"
            ),
        )
        .in_file(diagram),
    )
}

#[cfg(test)]
mod sequence_pipeline_tests {
    use super::*;
    use crate::resolving::resolve_single;

    /// Parsing a sequence diagram must succeed end-to-end (parse → resolve).
    /// Before the fix this returned Err("Sequence diagrams not implemented").
    #[test]
    fn test_sequence_diagram_resolves_without_error() {
        let content = "\
@startuml
participant A
participant B
A -> B : call
B --> A : reply
@enduml";

        let path = Rc::new(PathBuf::from("test.puml"));
        let parsed = parse_puml_file(
            &path,
            content,
            &SourceMap::identity(),
            LogLevel::Info,
            DiagramType::Sequence,
        )
        .expect("sequence parse must succeed");

        let resolved = resolve_single(parsed);
        assert!(
            resolved.is_ok(),
            "sequence diagram must resolve without error; got: {:?}",
            resolved.err()
        );
    }
}

#[cfg(test)]
mod group_pipeline_tests {
    use super::*;
    use crate::resolving::ResolvedDiagram;

    fn parse(name: &str, content: &str, diagram_type: DiagramType) -> ParsedDiagram {
        let path = Rc::new(PathBuf::from(name));
        parse_puml_file(
            &path,
            content,
            &SourceMap::identity(),
            LogLevel::Info,
            diagram_type,
        )
        .unwrap_or_else(|error| panic!("{name} must parse: {error}"))
    }

    /// One call covering several kinds resolves each kind as its own group
    /// and returns the results in input order.
    #[test]
    fn mixed_kinds_resolve_per_kind_in_input_order() {
        let names: Vec<String> = [
            "scenario.puml",
            "class_detail.puml",
            "component_overview.puml",
            "cast.puml",
            "class_overview.puml",
            "component_detail.puml",
        ]
        .map(String::from)
        .to_vec();
        let parsed = vec![
            parse(
                "scenario.puml",
                "@startuml\nu -> u : call()\nactivate u\n@enduml",
                DiagramType::Sequence,
            ),
            parse(
                "class_detail.puml",
                "@startuml\nclass Sink {\n  +Write() : void\n}\n@enduml",
                DiagramType::Class,
            ),
            parse(
                "component_overview.puml",
                "@startuml\npackage \"pkg\" as pkg <<SEooC>> {\n  component \"Comp\" as Comp <<component>>\n}\n@enduml",
                DiagramType::Component,
            ),
            parse(
                "cast.puml",
                "@startuml\nparticipant \"pkg::Comp\" as u\n@enduml",
                DiagramType::Sequence,
            ),
            parse(
                "class_overview.puml",
                "@startuml\npackage logging {\n  class Sink\n}\n@enduml",
                DiagramType::Class,
            ),
            parse(
                "component_detail.puml",
                "@startuml\ncomponent \"Comp\" as Comp <<component>> {\n  component \"Unit\" as Unit <<unit>>\n}\n@enduml",
                DiagramType::Component,
            ),
        ];

        let resolved = resolve_parsed_diagrams(&names, &parsed).expect("group must resolve");

        assert!(matches!(resolved[0], ResolvedDiagram::Sequence(_)));
        assert!(matches!(resolved[1], ResolvedDiagram::Class(_)));
        assert!(matches!(resolved[2], ResolvedDiagram::Component(_)));
        assert!(matches!(resolved[3], ResolvedDiagram::Sequence(_)));
        assert!(matches!(resolved[4], ResolvedDiagram::Class(_)));
        assert!(matches!(resolved[5], ResolvedDiagram::Component(_)));

        let ResolvedDiagram::Class(detail) = &resolved[1] else {
            unreachable!()
        };
        assert_eq!(detail.entities[0].id, "logging.Sink");
    }

    /// A group error names the file it occurs in, not the first file of the
    /// call.
    #[test]
    fn group_error_names_the_failing_file() {
        let names: Vec<String> = ["fine.puml", "broken.puml"].map(String::from).to_vec();
        let parsed = vec![
            parse(
                "fine.puml",
                "@startuml\nclass Sink {\n  +Write() : void\n}\n@enduml",
                DiagramType::Class,
            ),
            parse(
                "broken.puml",
                "@startuml\nghost -> ghost : call()\n@enduml",
                DiagramType::Component,
            ),
        ];

        let error = resolve_parsed_diagrams(&names, &parsed)
            .expect_err("an unresolved reference must fail the group")
            .to_string();

        assert!(error.contains("broken.puml"), "got: {error}");
        assert!(!error.contains("fine.puml"), "got: {error}");
    }
}

#[cfg(test)]
mod cli_input_tests {
    use super::*;
    use clap::Parser;
    use std::fs;
    use std::path::Path;

    fn unique_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("puml_cli_{}_{}_{}", tag, std::process::id(), nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, content: &str) {
        fs::write(path, content).unwrap();
    }

    fn execute_with(argv: &[&str]) -> Result<(), String> {
        let args = Args::parse_from(std::iter::once("puml_cli").chain(argv.iter().copied()));
        execute(&args, LogLevel::Warn).map_err(|error| error.to_string())
    }

    /// `--folders` files of one kind are one group: `b.puml` relates to a
    /// component only `a.puml` declares.
    #[test]
    fn folder_files_resolve_as_one_group() {
        let dir = unique_dir("folders");
        write(
            &dir.join("a.puml"),
            "@startuml\ncomponent A <<component>>\n@enduml",
        );
        write(
            &dir.join("b.puml"),
            "@startuml\ncomponent B <<component>>\nB --> A\n@enduml",
        );
        let out = dir.join("out");

        let result = execute_with(&[
            "--folders",
            dir.to_str().unwrap(),
            "--diagram-type",
            "component",
            "--fbs-output-dir",
            out.to_str().unwrap(),
        ]);

        fs::remove_dir_all(&dir).ok();
        assert_eq!(result, Ok(()));
    }

    /// The same files without `--folders` grouping each fail alone.
    #[test]
    fn separate_invocations_do_not_share_a_group() {
        let dir = unique_dir("single");
        write(
            &dir.join("b.puml"),
            "@startuml\ncomponent B <<component>>\nB --> A\n@enduml",
        );

        let result = execute_with(&[
            "--file",
            dir.join("b.puml").to_str().unwrap(),
            "--diagram-type",
            "component",
        ]);

        fs::remove_dir_all(&dir).ok();
        assert!(result.unwrap_err().contains("A"));
    }

    #[test]
    fn duplicate_file_is_an_error() {
        let dir = unique_dir("duplicate");
        write(&dir.join("a.puml"), "@startuml\ncomponent A\n@enduml");
        let file = dir.join("a.puml");

        let result = execute_with(&[
            "--file",
            file.to_str().unwrap(),
            "--file",
            file.to_str().unwrap(),
        ]);

        fs::remove_dir_all(&dir).ok();
        assert!(result.unwrap_err().starts_with("Duplicate --file entry: "));
    }

    #[test]
    fn source_name_count_must_match_file_count() {
        let dir = unique_dir("source_name");
        write(&dir.join("a.puml"), "@startuml\ncomponent A\n@enduml");
        write(&dir.join("b.puml"), "@startuml\ncomponent B\n@enduml");

        let result = execute_with(&[
            "--file",
            dir.join("a.puml").to_str().unwrap(),
            "--file",
            dir.join("b.puml").to_str().unwrap(),
            "--source-name",
            "pkg/a.puml",
        ]);

        fs::remove_dir_all(&dir).ok();
        assert!(result
            .unwrap_err()
            .starts_with("--source-name must be given exactly once per input file"));
    }

    #[test]
    fn plantuml_extension_is_rejected() {
        let dir = unique_dir("extension");
        write(&dir.join("a.plantuml"), "@startuml\ncomponent A\n@enduml");
        let file = dir.join("a.plantuml");

        let result = execute_with(&["--file", file.to_str().unwrap()]);

        fs::remove_dir_all(&dir).ok();
        assert!(result
            .unwrap_err()
            .starts_with("File is not a .puml file: "));
    }

    #[test]
    fn other_diagram_kind_is_named_when_component_is_expected() {
        for (content, kind) in [
            (
                "@startuml\nclass Sink {\n  +Write() : void\n}\n@enduml",
                "Class",
            ),
            ("@startuml\nstart\n:Do work;\nstop\n@enduml", "Activity"),
            (
                "@startuml\nparticipant A\nA -> A : call\n@enduml",
                "Sequence",
            ),
        ] {
            let path = Rc::new(PathBuf::from("d.puml"));
            let error = parse_puml_file(
                &path,
                content,
                &SourceMap::identity(),
                LogLevel::Warn,
                DiagramType::Component,
            )
            .err()
            .unwrap_or_else(|| panic!("{kind} diagram must not parse as Component"))
            .to_string();

            assert!(
                error.starts_with(&format!(
                    "d.puml: expected a Component diagram, found a {kind} diagram\n  Component parser error: "
                )),
                "{error}"
            );
        }
    }

    const MAIN_DIAGRAM: &str = "@startuml\n' note\n\nparticipant A\nparticipant B\n\
        !include sub/frag.puml\nA -> B : last\n@enduml\n";
    const FRAGMENT: &str = "' fragment\nA -> B : first\nB --> A : second\n";

    /// Every `{file, line}` pair of the parsed diagram.
    fn source_locations(parsed: &ParsedDiagram) -> Vec<(String, u64)> {
        fn collect(value: &serde_json::Value, found: &mut Vec<(String, u64)>) {
            match value {
                serde_json::Value::Object(object) => {
                    if let (Some(file), Some(line)) = (
                        object.get("file").and_then(|v| v.as_str()),
                        object.get("line").and_then(|v| v.as_u64()),
                    ) {
                        found.push((file.to_string(), line));
                    }
                    object.values().for_each(|v| collect(v, found));
                }
                serde_json::Value::Array(items) => items.iter().for_each(|v| collect(v, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        collect(&serde_json::to_value(parsed).unwrap(), &mut found);
        found
    }

    fn load(argv: &[&str]) -> Result<Vec<ParsedDiagram>, String> {
        let args = Args::parse_from(std::iter::once("puml_cli").chain(argv.iter().copied()));
        load_diagrams(&args, LogLevel::Warn, &mut [])
            .map(|(_, parsed)| parsed)
            .map_err(|error| error.to_string())
    }

    #[test]
    fn included_fragment_is_expanded_and_keeps_its_own_source_locations() {
        let dir = unique_dir("include");
        write(&dir.join("main.puml"), MAIN_DIAGRAM);
        fs::create_dir_all(dir.join("sub")).unwrap();
        write(&dir.join("sub/frag.puml"), FRAGMENT);

        let parsed = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--source-name",
            "pkg/main.puml",
            "--include-file",
            dir.join("sub/frag.puml").to_str().unwrap(),
            "--include-source-name",
            "pkg/sub/frag.puml",
            "--diagram-type",
            "sequence",
        ]);

        fs::remove_dir_all(&dir).ok();
        let locations = source_locations(&parsed.unwrap()[0]);
        for expected in [
            ("pkg/sub/frag.puml", 2),
            ("pkg/sub/frag.puml", 3),
            ("pkg/main.puml", 7),
        ] {
            assert!(
                locations.contains(&(expected.0.to_string(), expected.1)),
                "{expected:?} not in {locations:?}"
            );
        }
        assert!(
            !locations
                .iter()
                .any(|(file, line)| file == "pkg/main.puml" && *line > 8),
            "{locations:?}"
        );
    }

    fn load_include(diagram_name: &str, fragment_name: &str) -> Result<Vec<ParsedDiagram>, String> {
        let dir = unique_dir("repo_include");
        write(&dir.join("main.puml"), MAIN_DIAGRAM);
        fs::create_dir_all(dir.join("sub")).unwrap();
        write(&dir.join("sub/frag.puml"), FRAGMENT);
        let result = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--source-name",
            diagram_name,
            "--include-file",
            dir.join("sub/frag.puml").to_str().unwrap(),
            "--include-source-name",
            fragment_name,
            "--diagram-type",
            "sequence",
        ]);
        fs::remove_dir_all(&dir).ok();
        result
    }

    #[test]
    fn include_within_another_repository_is_accepted() {
        load_include("../dep+/pkg/main.puml", "../dep+/pkg/sub/frag.puml").unwrap();
    }

    #[test]
    fn include_without_source_name_is_not_checked_for_repositories() {
        let dir = unique_dir("repo_include_unnamed");
        write(&dir.join("main.puml"), MAIN_DIAGRAM);
        fs::create_dir_all(dir.join("sub")).unwrap();
        write(&dir.join("sub/frag.puml"), FRAGMENT);
        let result = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--source-name",
            "../dep+/pkg/main.puml",
            "--include-file",
            dir.join("sub/frag.puml").to_str().unwrap(),
            "--diagram-type",
            "sequence",
        ]);
        fs::remove_dir_all(&dir).ok();
        result.unwrap();
    }

    #[test]
    fn include_across_repositories_is_rejected() {
        for (diagram, fragment) in [
            ("pkg/main.puml", "../dep+/pkg/sub/frag.puml"),
            ("../dep+/pkg/main.puml", "pkg/sub/frag.puml"),
            ("../dep+/pkg/main.puml", "../other+/pkg/sub/frag.puml"),
        ] {
            let error = load_include(diagram, fragment).unwrap_err();
            assert!(
                error.contains(&format!("!include of {fragment} crosses repositories")),
                "{error}"
            );
        }
    }

    #[test]
    fn diagram_without_includes_keeps_its_source_locations() {
        let dir = unique_dir("plain");
        write(
            &dir.join("main.puml"),
            "@startuml\n\nparticipant A\nA -> A : call\n@enduml\n",
        );
        write(&dir.join("unused.puml"), FRAGMENT);

        let parsed = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--source-name",
            "pkg/main.puml",
            "--include-file",
            dir.join("unused.puml").to_str().unwrap(),
            "--diagram-type",
            "sequence",
        ]);

        fs::remove_dir_all(&dir).ok();
        let locations = source_locations(&parsed.unwrap()[0]);
        assert!(
            locations.contains(&("pkg/main.puml".to_string(), 4)),
            "{locations:?}"
        );
    }

    #[test]
    fn include_of_an_undeclared_file_names_the_directive() {
        let dir = unique_dir("undeclared");
        write(&dir.join("main.puml"), MAIN_DIAGRAM);
        fs::create_dir_all(dir.join("sub")).unwrap();
        write(&dir.join("sub/frag.puml"), FRAGMENT);

        let error = load(&["--file", dir.join("main.puml").to_str().unwrap()]).unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(error.starts_with("include preprocess failed: "), "{error}");
        assert!(
            error.contains("main.puml:6: !include \"sub/frag.puml\""),
            "{error}"
        );
        assert!(error.contains("--include-file"), "{error}");
    }

    #[test]
    fn include_of_an_undeclared_file_uses_the_source_name() {
        let dir = unique_dir("undeclared_named");
        write(&dir.join("main.puml"), MAIN_DIAGRAM);

        let error = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--source-name",
            "pkg/main.puml",
        ])
        .unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(
            error.contains(
                "pkg/main.puml:6: !include \"sub/frag.puml\" resolves to pkg/sub/frag.puml,"
            ),
            "{error}"
        );
        assert!(!error.contains(dir.to_str().unwrap()), "{error}");
    }

    #[test]
    fn syntax_error_in_a_fragment_names_the_fragment_line() {
        let dir = unique_dir("syntax");
        write(&dir.join("main.puml"), MAIN_DIAGRAM);
        fs::create_dir_all(dir.join("sub")).unwrap();
        write(
            &dir.join("sub/frag.puml"),
            "' fragment\nA -> B : first\n??? not uml\n",
        );

        let error = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--include-file",
            dir.join("sub/frag.puml").to_str().unwrap(),
            "--include-source-name",
            "pkg/sub/frag.puml",
        ])
        .unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(
            error.contains("Failed at pkg/sub/frag.puml:3 (expanded line "),
            "{error}"
        );
        assert!(error.contains("??? not uml"), "{error}");
    }

    #[test]
    fn syntax_error_in_a_fragment_names_the_fragment_line_for_a_typed_diagram() {
        let dir = unique_dir("typed_syntax");
        write(
            &dir.join("main.puml"),
            "@startuml\n' note\n\n!include frag.puml\ncomponent B <<component>>\n@enduml\n",
        );
        write(
            &dir.join("frag.puml"),
            "' fragment\ncomponent A <<component>>\n??? not uml\n",
        );

        let error = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--include-file",
            dir.join("frag.puml").to_str().unwrap(),
            "--include-source-name",
            "pkg/frag.puml",
            "--diagram-type",
            "component",
        ])
        .unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(
            error.contains("Failed at pkg/frag.puml:3 (expanded line "),
            "{error}"
        );
        assert!(error.contains("??? not uml"), "{error}");
    }

    #[test]
    fn sarif_output_lists_each_file_that_does_not_parse() {
        let dir = unique_dir("sarif_unparsed");
        write(&dir.join("a.puml"), "@startuml\n??? not uml\n@enduml\n");
        write(&dir.join("b.puml"), "@startuml\n??? not uml\n@enduml\n");
        let sarif = dir.join("out.sarif");
        let mut argv = vec!["puml_cli", "--sarif-output", sarif.to_str().unwrap()];
        let files = ["a.puml", "b.puml"].map(|name| dir.join(name));
        for (file, name) in files.iter().zip(["pkg/a.puml", "pkg/b.puml"]) {
            argv.extend(["--file", file.to_str().unwrap(), "--source-name", name]);
        }

        let code = crate::run(&Args::parse_from(argv));

        let log: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&sarif).unwrap()).unwrap();
        fs::remove_dir_all(&dir).ok();
        assert_eq!(code, 1);
        let uris: Vec<&str> = log["runs"][0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|result| {
                result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"].as_str()
            })
            .collect();
        assert_eq!(uris, ["pkg/a.puml", "pkg/b.puml"]);
    }

    #[test]
    fn every_file_that_does_not_parse_is_reported() {
        let dir = unique_dir("all_unparsed");
        write(&dir.join("a.puml"), "@startuml\n??? not uml\n@enduml\n");
        write(&dir.join("b.puml"), "@startuml\nparticipant A\n@enduml\n");
        write(
            &dir.join("c.puml"),
            "@startuml\n!include gone.puml\n@enduml\n",
        );
        let files = ["a.puml", "b.puml", "c.puml"].map(|name| dir.join(name));
        let mut argv = Vec::new();
        for (file, name) in files.iter().zip(["pkg/a.puml", "pkg/b.puml", "pkg/c.puml"]) {
            argv.extend(["--file", file.to_str().unwrap(), "--source-name", name]);
        }

        let error = load(&argv).unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(
            error.starts_with("Parsing FAILED for 2 files:\n\n  [1] "),
            "{error}"
        );
        let (first, second) = error.split_once("\n\n  [2] ").expect("two findings");
        assert!(first.contains("pkg/a.puml"), "{error}");
        assert!(second.contains("pkg/c.puml:2: !include"), "{error}");
        assert!(!error.contains("pkg/b.puml"), "{error}");
    }

    #[test]
    fn a_parser_error_without_location_names_its_file() {
        let dir = unique_dir("unnamed");
        write(
            &dir.join("a.puml"),
            "@startuml\nclass A {\n??? not uml\n}\n@enduml\n",
        );

        let error = load(&[
            "--file",
            dir.join("a.puml").to_str().unwrap(),
            "--source-name",
            "pkg/a.puml",
            "--diagram-type",
            "class",
        ])
        .unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(error.starts_with("pkg/a.puml: Pest error: "), "{error}");
    }

    /// `a.puml` alone would fail to resolve.
    #[test]
    fn nothing_is_resolved_or_written_when_a_file_does_not_parse() {
        let dir = unique_dir("no_resolve");
        write(
            &dir.join("a.puml"),
            "@startuml\ncomponent B <<component>>\nB --> A\n@enduml\n",
        );
        write(&dir.join("b.puml"), "@startuml\n??? not uml\n@enduml\n");
        let out = dir.join("out");

        let error = execute_with(&[
            "--folders",
            dir.to_str().unwrap(),
            "--fbs-output-dir",
            out.to_str().unwrap(),
        ])
        .unwrap_err();

        let written = fs::read_dir(&out).unwrap().count();
        fs::remove_dir_all(&dir).ok();
        assert!(error.starts_with("Failed to parse "), "{error}");
        assert!(!error.contains("Resolve error"), "{error}");
        assert_eq!(written, 0);
    }

    #[test]
    fn include_file_must_not_be_an_input_diagram() {
        let dir = unique_dir("both");
        write(
            &dir.join("main.puml"),
            "@startuml\nparticipant A\n@enduml\n",
        );
        let main = dir.join("main.puml");

        let error = load(&[
            "--file",
            main.to_str().unwrap(),
            "--include-file",
            main.to_str().unwrap(),
        ])
        .unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(
            error.starts_with("--include-file entry is also an input diagram"),
            "{error}"
        );
    }

    #[test]
    fn include_source_name_must_match_the_include_files() {
        let dir = unique_dir("names");
        write(
            &dir.join("main.puml"),
            "@startuml\nparticipant A\n@enduml\n",
        );
        write(&dir.join("frag.puml"), FRAGMENT);

        let error = load(&[
            "--file",
            dir.join("main.puml").to_str().unwrap(),
            "--include-file",
            dir.join("frag.puml").to_str().unwrap(),
            "--include-source-name",
            "a.puml",
            "--include-source-name",
            "b.puml",
        ])
        .unwrap_err();

        fs::remove_dir_all(&dir).ok();
        assert!(
            error.starts_with("--include-source-name must be given exactly once per include file"),
            "{error}"
        );
    }

    #[test]
    fn locations_of_every_diagram_kind_with_locations_are_remapped() {
        for (diagram_type, main, fragment) in [
            (
                "class",
                "@startuml\n\n!include frag.puml\nclass B\n@enduml\n",
                "' fragment\nclass A {\n  +Run() : void\n}\n",
            ),
            (
                "component",
                "@startuml\n\n!include frag.puml\ncomponent B <<component>>\n@enduml\n",
                "' fragment\ncomponent A <<component>>\n",
            ),
        ] {
            let dir = unique_dir(diagram_type);
            write(&dir.join("main.puml"), main);
            write(&dir.join("frag.puml"), fragment);

            let parsed = load(&[
                "--file",
                dir.join("main.puml").to_str().unwrap(),
                "--source-name",
                "pkg/main.puml",
                "--include-file",
                dir.join("frag.puml").to_str().unwrap(),
                "--include-source-name",
                "pkg/frag.puml",
                "--diagram-type",
                diagram_type,
            ]);

            fs::remove_dir_all(&dir).ok();
            let locations = source_locations(&parsed.unwrap()[0]);
            assert!(
                locations.contains(&("pkg/frag.puml".to_string(), 2)),
                "{diagram_type}: {locations:?}"
            );
            assert!(
                locations.iter().any(|(file, _)| file == "pkg/main.puml"),
                "{diagram_type}: {locations:?}"
            );
        }
    }

    #[test]
    fn include_file_is_rejected_in_fta_mode() {
        let error = Args::try_parse_from([
            "puml_cli",
            "--file",
            "a.puml",
            "--fta-output-dir",
            "out",
            "--include-file",
            "frag.puml",
        ])
        .unwrap_err();

        assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
    }
}

#[cfg(test)]
mod fta_pipeline_tests {
    use super::*;
    use clap::Parser;
    use puml_utils::LogLevel;
    use std::fs;
    use std::path::Path;

    // Minimal metamodel: just enough procedure definitions for the include
    // expander to inline.  Topology is read from the original macro calls, so
    // the bodies are irrelevant.
    const TEST_METAMODEL: &str = "@startuml\n\
        !procedure $FailureMode($name, $alias)\n\
        rectangle \"$name\" as $alias\n\
        !endprocedure\n\
        !procedure $OrGate($alias, $connection)\n\
        rectangle \" \" as $alias\n\
        !endprocedure\n\
        !procedure $TransferInGate($alias, $connection)\n\
        rectangle \" \" as $alias\n\
        !endprocedure\n\
        !procedure $RootCause($name, $alias, $connection)\n\
        usecase \"$name\" as $alias\n\
        !endprocedure\n\
        @enduml\n";

    fn unique_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("puml_fta_{}_{}_{}", tag, std::process::id(), nanos));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    fn diagram(fm_name: &str, fm_fqn: &str, cm_alias: &str) -> String {
        format!(
            "@startuml\n!include fta_metamodel.puml\n\
             $FailureMode(\"{fm_name}\", \"{fm_fqn}\")\n\
             $OrGate(\"OG\", \"{fm_fqn}\")\n\
             $RootCause(\"a control measure\", \"{cm_alias}\", \"OG\")\n@enduml\n",
        )
    }

    fn args_for(out: &Path, files: &[&Path]) -> Args {
        let mut argv: Vec<String> = vec!["puml_cli".to_string()];
        for f in files {
            argv.push("--file".to_string());
            argv.push(f.to_str().unwrap().to_string());
        }
        argv.push("--fta-output-dir".to_string());
        argv.push(out.to_str().unwrap().to_string());
        argv.push("--fta-package".to_string());
        argv.push("TestFta".to_string());
        Args::parse_from(argv)
    }

    #[test]
    fn run_fta_emits_trlc_stub_without_rewriting_diagram() {
        let dir = unique_dir("emit");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let a = dir.join("a.puml");
        write(&a, &diagram("FM A", "Lib.FmA", "CmA"));
        let out = dir.join("out");

        let args = args_for(&out, &[&a]);
        run_fta(&args, out.to_str().unwrap(), "TestFta", LogLevel::Warn).expect("run_fta");

        // FTA mode is analysis-only: it does not rewrite or emit the diagram
        // (Sphinx/PlantUML renders the authored .puml, resolving the metamodel
        // via the global include path).
        assert!(!out.join("a.puml").exists());

        // TRLC stub: one RootCause record linking straight to the failure mode.
        let trlc = fs::read_to_string(out.join("fta_events.trlc")).unwrap();
        assert!(trlc.contains("package TestFta"));
        assert!(trlc.contains("import Lib"));
        assert!(trlc.contains("ScoreReq.RootCause CmA {"));
        assert!(trlc.contains("failure_modes = [Lib.FmA]"));
        assert!(!trlc.contains("FtaFailureMode"));

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_fta_aggregates_multiple_diagrams() {
        let dir = unique_dir("multi");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let a = dir.join("a.puml");
        let b = dir.join("b.puml");
        write(&a, &diagram("FM A", "Lib.FmA", "CmA"));
        write(&b, &diagram("FM B", "Lib.FmB", "CmB"));
        let out = dir.join("out");

        let args = args_for(&out, &[&a, &b]);
        run_fta(&args, out.to_str().unwrap(), "TestFta", LogLevel::Warn).expect("run_fta");

        let trlc = fs::read_to_string(out.join("fta_events.trlc")).unwrap();
        assert!(trlc.contains("ScoreReq.RootCause CmA {"));
        assert!(trlc.contains("failure_modes = [Lib.FmA]"));
        assert!(trlc.contains("ScoreReq.RootCause CmB {"));
        assert!(trlc.contains("failure_modes = [Lib.FmB]"));

        let trees: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(out.join("fault_trees.json")).unwrap())
                .unwrap();
        assert_eq!(trees["trees"][0]["diagram"], "a.puml");
        assert_eq!(trees["trees"][0]["root_causes"], serde_json::json!(["CmA"]));
        assert_eq!(
            trees["trees"][1]["failure_modes"],
            serde_json::json!(["Lib.FmB"])
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn transfer_subtrees_preserve_only_reachable_causes_and_gate_evidence() {
        let (dir, result) = run_transfer_fta(
            "subtrees",
            &[
                (
                    "channel.puml",
                    r#"@startuml
$FailureMode("Channel broken", "Demo.ChannelBroken")
$IntermediateEvent("Overload", "Overload", "Demo.ChannelBroken")
$RootCause("Queue full", "QueueFull", "Overload")
$RootCause("Cable disconnected", "CableDisconnected", "Demo.ChannelBroken")
$TransferInGate("Shared clock", "SharedClock", "ChannelClockIn", "Overload")
@enduml
"#
                    .into(),
                ),
                (
                    "shared.puml",
                    r#"@startuml
$TransferOutEvent("Shared clock", "SharedClock")
$RootCause("Clock stalled", "ClockStalled", "SharedClock")
@enduml
"#
                    .into(),
                ),
                (
                    "service.puml",
                    r#"@startuml
$FailureMode("Service lost", "Demo.ServiceLost")
$OrGate("ServiceGate", "Demo.ServiceLost")
$TransferInGate("Overload", "Demo.ChannelBroken.Overload", "OverloadIn", "ServiceGate")
$TransferInGate("Shared clock", "SharedClock", "ClockIn", "ServiceGate")
$TransferInGate("Shared clock", "SharedClock", "OtherClockIn", "ServiceGate")
@enduml
"#
                    .into(),
                ),
            ],
        );
        result.expect("transfer subtrees");
        let trlc = fs::read_to_string(dir.join("out/fta_events.trlc")).unwrap();
        let modes = |cause: &str| {
            trlc.split_once(&format!("RootCause {cause} {{"))
                .unwrap()
                .1
                .lines()
                .find(|line| line.contains("failure_modes"))
                .unwrap()
                .trim()
        };
        assert_eq!(
            modes("CableDisconnected"),
            "failure_modes = [Demo.ChannelBroken]"
        );
        assert_eq!(
            modes("QueueFull"),
            "failure_modes = [Demo.ChannelBroken, Demo.ServiceLost]"
        );
        assert_eq!(modes("ClockStalled"), modes("QueueFull"));

        let evidence: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("out/fault_trees.json")).unwrap())
                .unwrap();
        assert_eq!(
            evidence["via"]["QueueFull"]["Demo.ServiceLost"],
            serde_json::json!([
                {"diagram": "service.puml", "line": 4, "alias": "OverloadIn"}
            ])
        );
        let clock_gates: Vec<_> = evidence["via"]["ClockStalled"]["Demo.ServiceLost"]
            .as_array()
            .unwrap()
            .iter()
            .map(|gate| gate["alias"].as_str().unwrap())
            .collect();
        assert_eq!(
            clock_gates,
            ["ChannelClockIn", "OverloadIn", "ClockIn", "OtherClockIn"]
        );
        assert_eq!(evidence["transfer_links"].as_array().unwrap().len(), 4);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn via_evidence_leaves_out_causes_the_failure_mode_draws_itself() {
        let (dir, result) = run_transfer_fta(
            "via_own",
            &[(
                "a.puml",
                r#"@startuml
$FailureMode("A", "Demo.A")
$OrGate("G", "Demo.A")
$RootCause("Own", "Own", "G")
$TransferInGate("Shared", "Shared", "SharedIn", "G")
$TransferOutEvent("Shared", "Shared")
$RootCause("Own", "Own", "Shared")
$RootCause("Other", "Other", "Shared")
@enduml
"#
                .into(),
            )],
        );
        result.expect("transfer");
        let evidence: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dir.join("out/fault_trees.json")).unwrap())
                .unwrap();
        assert!(evidence["via"].get("Own").is_none());
        assert_eq!(
            evidence["via"]["Other"]["Demo.A"],
            serde_json::json!([{"diagram": "a.puml", "line": 5, "alias": "SharedIn"}])
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn transfer_into_another_branch_is_not_a_cycle_until_it_reaches_the_source_gate() {
        let model = |back: &str| {
            format!(
                r#"@startuml
$FailureMode("A", "Demo.A")
$IntermediateEvent("A branch", "AIn", "Demo.A")
$TransferInGate("B branch", "Demo.B.BIn", "FromA", "AIn")
$IntermediateEvent("A other", "AOther", "Demo.A")
$RootCause("Cause", "Cause", "AOther")
$FailureMode("B", "Demo.B")
$IntermediateEvent("B branch", "BIn", "Demo.B")
$TransferInGate("A {back}", "Demo.A.{alias}", "FromB", "BIn")
@enduml
"#,
                alias = if back == "branch" { "AIn" } else { "AOther" }
            )
        };
        let (dir, result) = run_transfer_fta("branch_cycles", &[("same.puml", model("other"))]);
        result.expect("cross-tree transfer that does not return to the source gate");
        fs::remove_dir_all(&dir).unwrap();
        let (dir, result) = run_transfer_fta("branch_cycle", &[("same.puml", model("branch"))]);
        assert!(result.unwrap_err().contains("$TransferInGate cycle"));
        fs::remove_dir_all(&dir).unwrap();
    }

    fn transfer_diagram(fm_fqn: &str, targets: &[&str]) -> String {
        let gates: String = targets
            .iter()
            .map(|target| format!("$TransferInGate(\"{target}\", \"OG\")\n"))
            .collect();
        format!(
            "@startuml\n!include fta_metamodel.puml\n\
             $FailureMode(\"transferring\", \"{fm_fqn}\")\n\
             $OrGate(\"OG\", \"{fm_fqn}\")\n{gates}@enduml\n",
        )
    }

    fn check_fta_diagram(tag: &str, body: &str) -> (PathBuf, Result<(), String>) {
        let dir = unique_dir(tag);
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let a = dir.join("a_fta.puml");
        write(
            &a,
            &format!(
                "@startuml\n!include fta_metamodel.puml\n\
                 $FailureMode(\"FM\", \"Lib.Fm\")\n$OrGate(\"OG\", \"Lib.Fm\")\n{body}@enduml\n"
            ),
        );
        let args = Args::parse_from(["puml_cli", "--fta-check", "--file", a.to_str().unwrap()]);
        let result = check_fta(&args, LogLevel::Warn).map_err(|e| e.to_string());
        (dir, result)
    }

    #[test]
    fn fta_check_turns_diagram_defects_into_errors() {
        let cases = [
            (
                "dangling_rc",
                "$RootCause(\"cm\", \"Cm\", \"Missing\")\n",
                "$RootCause \"Cm\"",
            ),
            (
                "dangling_transfer",
                "$TransferInGate(\"Other.Fm\", \"Missing\")\n",
                "$TransferInGate \"Other.Fm\"",
            ),
            (
                "dup_alias",
                "$OrGate(\"OG\", \"Lib.Fm\")\n$RootCause(\"cm\", \"Cm\", \"OG\")\n",
                "duplicate alias \"OG\"",
            ),
        ];
        for (tag, body, expected) in cases {
            let (dir, result) = check_fta_diagram(tag, body);
            let err = result.unwrap_err();
            assert!(
                err.contains("a_fta.puml") && err.contains(expected),
                "{err}"
            );
            fs::remove_dir_all(&dir).ok();
        }
    }

    #[test]
    fn fta_check_reports_every_finding() {
        let (dir, result) = check_fta_diagram(
            "all_findings",
            "$RootCause(\"a\", \"A\", \"Missing\")\n$RootCause(\"b\", \"B\", \"AlsoMissing\")\n",
        );
        let err = result.unwrap_err();
        assert!(err.contains("\"A\"") && err.contains("\"B\""), "{err}");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn fta_check_accepts_valid_diagram_and_writes_nothing() {
        let (dir, result) = check_fta_diagram("valid", "$RootCause(\"cm\", \"Cm\", \"OG\")\n");
        result.expect("valid diagram");
        assert!(!dir.join("out").exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn fta_dangling_root_cause_only_warns_when_generating() {
        let dir = unique_dir("lenient");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let a = dir.join("a_fta.puml");
        write(
            &a,
            "@startuml\n!include fta_metamodel.puml\n\
             $FailureMode(\"FM\", \"Lib.Fm\")\n$RootCause(\"cm\", \"Cm\", \"Missing\")\n@enduml\n",
        );
        let out = dir.join("out");
        let args = args_for(&out, &[&a]);
        run_fta(&args, out.to_str().unwrap(), "TestFta", LogLevel::Warn).expect("lenient run");
        assert!(out.join("fta_events.trlc").exists());
        fs::remove_dir_all(&dir).ok();
    }

    fn run_transfer_fta(tag: &str, diagrams: &[(&str, String)]) -> (PathBuf, Result<(), String>) {
        let dir = unique_dir(tag);
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let files: Vec<PathBuf> = diagrams
            .iter()
            .map(|(name, content)| {
                let path = dir.join(name);
                write(&path, content);
                path
            })
            .collect();
        let refs: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
        let out = dir.join("out");
        let args = args_for(&out, &refs);
        let result = run_fta(&args, out.to_str().unwrap(), "TestFta", LogLevel::Warn)
            .map_err(|e| e.to_string());
        (dir, result)
    }

    #[test]
    fn run_fta_transfer_gate_inherits_root_causes_across_diagrams() {
        let (dir, result) = run_transfer_fta(
            "transfer",
            &[
                ("a_fta.puml", transfer_diagram("Lib.FmA", &["Lib.FmB2"])),
                (
                    "b_fta.puml",
                    "@startuml\n!include fta_metamodel.puml\n\
                     $FailureMode(\"FM B\", \"Lib.FmB1\", \"Lib.FmB2\")\n\
                     $OrGate(\"OG\", \"Lib.FmB1\")\n\
                     $RootCause(\"a control measure\", \"CmB\", \"OG\")\n@enduml\n"
                        .to_string(),
                ),
            ],
        );
        result.expect("run_fta");

        let trlc = fs::read_to_string(dir.join("out").join("fta_events.trlc")).unwrap();
        assert!(trlc.contains("ScoreReq.RootCause CmB {"));
        assert!(trlc.contains("failure_modes = [Lib.FmA, Lib.FmB1, Lib.FmB2]"));
        assert!(
            trlc.contains("diagram = \"b_fta.puml\"\n  line = 5\n"),
            "{trlc}"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_fta_transfer_gate_into_non_first_failure_mode_of_same_diagram() {
        let (dir, result) = run_transfer_fta(
            "transfer_same_diagram",
            &[(
                "a_fta.puml",
                "@startuml\n!include fta_metamodel.puml\n\
                 $FailureMode(\"FM A\", \"Lib.FmA\")\n\
                 $OrGate(\"OGA\", \"Lib.FmA\")\n\
                 $TransferInGate(\"Lib.FmB2\", \"OGA\")\n\
                 $FailureMode(\"FM B\", \"Lib.FmB1\", \"Lib.FmB2\")\n\
                 $OrGate(\"OGB\", \"Lib.FmB1\")\n\
                 $RootCause(\"a control measure\", \"CmB\", \"OGB\")\n@enduml\n"
                    .to_string(),
            )],
        );
        result.expect("run_fta");

        let trlc = fs::read_to_string(dir.join("out").join("fta_events.trlc")).unwrap();
        assert!(
            trlc.contains("failure_modes = [Lib.FmA, Lib.FmB1, Lib.FmB2]"),
            "{trlc}"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_fta_rejects_transfer_gate_aliasing_failure_mode_of_same_diagram() {
        let (dir, result) = run_transfer_fta(
            "transfer_alias_collision",
            &[(
                "a_fta.puml",
                "@startuml\n!include fta_metamodel.puml\n\
                 $FailureMode(\"FM A\", \"Lib.FmA\")\n\
                 $OrGate(\"OGA\", \"Lib.FmA\")\n\
                 $TransferInGate(\"Lib.FmB\", \"OGA\")\n\
                 $FailureMode(\"FM B\", \"Lib.FmB\")\n\
                 $OrGate(\"OGB\", \"Lib.FmB\")\n\
                 $RootCause(\"a control measure\", \"CmB\", \"OGB\")\n@enduml\n"
                    .to_string(),
            )],
        );
        let err = result.unwrap_err();
        assert!(err.contains("a_fta.puml:5"), "{err}");
        assert!(err.contains("Lib.FmB"), "{err}");
        assert!(err.contains("same alias"), "{err}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_fta_rejects_transfer_to_unknown_failure_mode() {
        let (dir, result) = run_transfer_fta(
            "transfer_unknown",
            &[
                ("a_fta.puml", transfer_diagram("Lib.FmA", &["Lib.Missing"])),
                ("b_fta.puml", diagram("FM B", "Lib.FmB", "CmB")),
            ],
        );
        let err = result.unwrap_err();
        assert!(err.contains("a_fta.puml"), "{err}");
        assert!(err.contains("Lib.Missing"), "{err}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_fta_rejects_transfer_gate_without_failure_mode_fqn() {
        let (dir, result) = run_transfer_fta(
            "transfer_alias",
            &[("a_fta.puml", transfer_diagram("Lib.FmA", &["Transfer1"]))],
        );
        let err = result.unwrap_err();
        assert!(err.contains("a_fta.puml"), "{err}");
        assert!(err.contains("Transfer1"), "{err}");
        assert!(err.contains("fully-qualified"), "{err}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_fta_rejects_transfer_cycle_across_diagrams() {
        let (dir, result) = run_transfer_fta(
            "transfer_cycle",
            &[
                ("a_fta.puml", transfer_diagram("Lib.FmA", &["Lib.FmB"])),
                ("b_fta.puml", transfer_diagram("Lib.FmB", &["Lib.FmA"])),
            ],
        );
        let err = result.unwrap_err();
        assert!(err.contains("cycle"), "{err}");
        assert!(err.contains("a_fta.puml:"), "{err}");
        assert!(err.contains("b_fta.puml:"), "{err}");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_fta_reports_every_diagram_that_fails() {
        let (dir, result) = run_transfer_fta(
            "all_failing",
            &[
                ("a_fta.puml", transfer_diagram("Lib.FmA", &["Transfer1"])),
                ("b_fta.puml", transfer_diagram("Lib.FmB", &["Transfer2"])),
            ],
        );
        let err = result.unwrap_err();
        assert!(err.starts_with("FTA check FAILED with 2 errors:"), "{err}");
        assert!(
            err.contains("a_fta.puml: FTA macro $TransferInGate at line 5"),
            "{err}"
        );
        assert!(err.contains("Transfer1"), "{err}");
        assert!(err.contains("Transfer2"), "{err}");
        assert!(!dir.join("out").join("fta_events.trlc").exists());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn fta_findings_are_located_by_the_input_path() {
        let dir = unique_dir("located");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let file = dir.join("a_fta.puml");
        write(&file, &transfer_diagram("Lib.FmA", &["Transfer1"]));
        let out = dir.join("out");
        let args = args_for(&out, &[&file]);

        let failure = run_fta(&args, out.to_str().unwrap(), "TestFta", LogLevel::Warn).unwrap_err();

        fs::remove_dir_all(&dir).ok();
        let diagnostics::Failure::Finding(finding) = failure else {
            panic!("expected one finding, got {failure}");
        };
        assert_eq!(&*finding.locations()[0].file, file.to_str().unwrap());
    }

    #[test]
    fn fta_findings_are_located_by_the_source_name() {
        let dir = unique_dir("located_by_name");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let file = dir.join("a_fta.puml");
        write(&file, &transfer_diagram("Lib.FmA", &["Transfer1"]));
        let args = Args::parse_from([
            "puml_cli",
            "--fta-check",
            "--file",
            file.to_str().unwrap(),
            "--source-name",
            "pkg/a_fta.puml",
        ]);

        let failure = check_fta(&args, LogLevel::Warn).unwrap_err();

        fs::remove_dir_all(&dir).ok();
        let diagnostics::Failure::Finding(finding) = failure else {
            panic!("expected one finding, got {failure}");
        };
        assert_eq!(&*finding.locations()[0].file, "pkg/a_fta.puml");
    }

    #[test]
    fn fta_source_names_are_paired_with_the_files_before_sorting() {
        let dir = unique_dir("names_paired");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let (a, b) = (dir.join("a_fta.puml"), dir.join("b_fta.puml"));
        write(&a, &transfer_diagram("Lib.FmA", &["Transfer1"]));
        write(&b, &diagram("FM B", "Lib.FmB", "CmB"));
        // The files are given out of order, the second without a defect.
        let args = Args::parse_from([
            "puml_cli",
            "--fta-check",
            "--file",
            b.to_str().unwrap(),
            "--source-name",
            "pkg/b_fta.puml",
            "--file",
            a.to_str().unwrap(),
            "--source-name",
            "pkg/a_fta.puml",
        ]);

        let failure = check_fta(&args, LogLevel::Warn).unwrap_err();

        fs::remove_dir_all(&dir).ok();
        let diagnostics::Failure::Finding(finding) = failure else {
            panic!("expected one finding, got {failure}");
        };
        assert_eq!(&*finding.locations()[0].file, "pkg/a_fta.puml");
    }

    #[test]
    fn fta_source_name_count_must_match_file_count() {
        let dir = unique_dir("fta_name_count");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let file = dir.join("a_fta.puml");
        write(&file, &diagram("FM A", "Lib.FmA", "CmA"));
        let args = Args::parse_from([
            "puml_cli",
            "--fta-check",
            "--file",
            file.to_str().unwrap(),
            "--source-name",
            "pkg/a_fta.puml",
            "--source-name",
            "pkg/b_fta.puml",
        ]);

        let error = check_fta(&args, LogLevel::Warn).unwrap_err().to_string();

        fs::remove_dir_all(&dir).ok();
        assert!(error.starts_with("--source-name must be given exactly once per input file"));
    }

    #[test]
    fn fta_findings_reach_the_sarif_log_at_their_line() {
        let dir = unique_dir("fta_sarif");
        write(&dir.join("fta_metamodel.puml"), TEST_METAMODEL);
        let file = dir.join("a_fta.puml");
        write(&file, &transfer_diagram("Lib.FmA", &["Transfer1"]));
        let sarif = dir.join("out.sarif");

        let code = crate::run(&Args::parse_from([
            "puml_cli",
            "--fta-check",
            "--file",
            file.to_str().unwrap(),
            "--source-name",
            "pkg/a_fta.puml",
            "--sarif-output",
            sarif.to_str().unwrap(),
        ]));

        let log: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&sarif).unwrap()).unwrap();
        fs::remove_dir_all(&dir).ok();
        assert_eq!(code, 1);
        let result = &log["runs"][0]["results"][0];
        assert_eq!(result["ruleId"], "fta.invalid-transfer-alias");
        let place = &result["locations"][0]["physicalLocation"];
        assert_eq!(place["artifactLocation"]["uri"], "pkg/a_fta.puml");
        assert!(place["region"]["startLine"].as_u64() > Some(0), "{place}");
    }

    #[test]
    fn run_fta_rejects_basename_collision() {
        let dir = unique_dir("collision");
        // Same basename "fta.puml" under two sub-directories.
        let d1 = dir.join("d1");
        let d2 = dir.join("d2");
        write(&d1.join("fta_metamodel.puml"), TEST_METAMODEL);
        write(&d2.join("fta_metamodel.puml"), TEST_METAMODEL);
        let f1 = d1.join("fta.puml");
        let f2 = d2.join("fta.puml");
        write(&f1, &diagram("FM A", "Lib.FmA", "CmA"));
        write(&f2, &diagram("FM B", "Lib.FmB", "CmB"));
        let out = dir.join("out");

        let args = args_for(&out, &[&f1, &f2]);
        let err = run_fta(&args, out.to_str().unwrap(), "TestFta", LogLevel::Warn).unwrap_err();
        assert!(err.to_string().contains("duplicate FTA diagram basename"));

        fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod output_wiring_tests {
    use super::*;
    use crate::inputs::source_path_for_output;
    use crate::resolving::resolve_single;
    use crate::sinks::serialize_resolved_diagram;
    use puml_utils::write_fbs_to_file;
    use std::fs;
    use std::path::Path;

    fn unique_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "puml_cli_wiring_{}_{}_{}",
            tag,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Remove a test's temp dir, surfacing (rather than silently swallowing)
    /// any cleanup failure so a locked/undeletable dir doesn't go unnoticed.
    fn cleanup_dir(dir: &Path) {
        if let Err(e) = fs::remove_dir_all(dir) {
            eprintln!(
                "warning: failed to remove temp dir {}: {}",
                dir.display(),
                e
            );
        }
    }

    /// An absolute path outside the workspace must never leak into the emitted
    /// `source` field; the fallback collapses to the file name only.
    #[test]
    fn source_path_for_output_does_not_leak_absolute_paths() {
        let outside = Path::new("/nonexistent/abs/dir/diagram.puml");
        let source = source_path_for_output(outside);
        assert_eq!(source, "diagram.puml");
        assert!(
            !source.starts_with('/'),
            "absolute path must not leak into source, got: {source}"
        );
    }

    /// With `--source-name`, `SourceLocation.file` (and thus the FlatBuffers
    /// output) must carry the corrected `source_file`, never the staging
    /// `path` handed to `parse_puml_file`. Mirrors the `output_source_path`
    /// call from the main parsing loop rather than spawning the binary.
    #[test]
    fn source_location_uses_corrected_source_not_staging_path() {
        let staging_path = Rc::new(PathBuf::from("_puml_inputs/dir_part__foo.puml"));
        let content = "@startuml\nclass Foo {\n}\n@enduml";

        let (source_file, source_path) =
            output_source_path(Some("real/pkg/foo.puml"), &staging_path);

        let parsed = parse_puml_file(
            &source_path,
            content,
            &SourceMap::identity(),
            LogLevel::Info,
            DiagramType::Class,
        )
        .expect("class parse must succeed");
        let resolved = resolve_single(parsed).expect("class diagram must resolve");
        let fbs_bytes = serialize_resolved_diagram(&resolved, None, &source_file);
        let fbs_text = String::from_utf8_lossy(&fbs_bytes);

        assert!(
            fbs_text.contains("real/pkg/foo.puml"),
            "expected the corrected source_file to be embedded in the FBS output"
        );
        assert!(
            !fbs_text.contains("_puml_inputs"),
            "the staging path must never leak into the FBS output, got: {fbs_text}"
        );
    }

    /// Without `--source-name`, `source_file` is
    /// `source_path_for_output`'s workspace-relative computation while
    /// `SourceLocation`s keep using the input path itself.
    #[test]
    fn source_location_falls_back_to_relative_path_without_source_name() {
        let path = Rc::new(PathBuf::from("relative/dir/foo.puml"));

        let (source_file, source_path) = output_source_path(None, &path);

        assert_eq!(source_file, source_path_for_output(&path));
        assert!(Rc::ptr_eq(&source_path, &path));
    }

    /// `--output-stem` must override every output file's name, independent of
    /// the input path's own basename.
    #[test]
    fn output_stem_overrides_output_filenames() {
        let content = "@startuml\nclass A {\n    +a\n}\n@enduml";
        let path = Rc::new(PathBuf::from("cls/original_name.puml"));

        let parsed = parse_puml_file(
            &path,
            content,
            &SourceMap::identity(),
            LogLevel::Info,
            DiagramType::Class,
        )
        .expect("class parse must succeed");
        let resolved = resolve_single(parsed).expect("class must resolve");

        let naming_path = output_naming_path(Some("overridden_stem"), &path);
        assert_eq!(
            naming_path.file_name().and_then(|n| n.to_str()),
            Some("overridden_stem")
        );

        let dir = unique_dir("output_stem");
        let source_file = source_path_for_output(&path);
        let buffer = serialize_resolved_diagram(&resolved, None, &source_file);
        let output = write_fbs_to_file(&buffer, &naming_path, &dir).expect("FBS must be written");

        assert_eq!(
            output.file_name().and_then(|n| n.to_str()),
            Some("overridden_stem.fbs.bin")
        );
        // The embedded source is unaffected by the naming override.
        assert!(
            String::from_utf8_lossy(&fs::read(&output).unwrap()).contains("cls/original_name.puml")
        );

        cleanup_dir(&dir);
    }

    /// `--output-stem` must be given once per input file, or not at all.
    #[test]
    fn output_stem_rejected_with_mismatched_count() {
        let err = require_one_per_file_or_none(&["a".to_string()], 2, "output-stem", "input file")
            .expect_err("must reject a count that matches neither 0 nor the file count");
        assert!(err.to_string().contains("--output-stem"));
        assert!(err.to_string().contains("2 input file"));

        require_one_per_file_or_none(
            &["a".to_string(), "b".to_string()],
            2,
            "output-stem",
            "input file",
        )
        .expect("one entry per input file must be fine");
        require_one_per_file_or_none(&[], 2, "output-stem", "input file")
            .expect("omitting the flag entirely must never trigger the check");
    }

    /// `--output-stem` must be a single path component: no separators, and
    /// not `.`/`..`.
    #[test]
    fn output_stem_validation_rejects_paths_and_empty_values() {
        validate_output_stem("valid_stem").expect("a plain identifier must be accepted");
        assert!(validate_output_stem("").is_err());
        assert!(validate_output_stem("has/slash").is_err());
        assert!(validate_output_stem(".").is_err());
        assert!(validate_output_stem("..").is_err());
    }
}

#[cfg(test)]
mod public_api_tests {
    use super::*;
    use clap::Parser;
    use std::fs;
    use std::path::Path;

    const CLASS_DIAGRAM: &str = "@startuml\n\
        namespace score.mw {\n\
        interface Skeleton {\n\
        + OfferService() : Result\n\
        + OfferService(int) : Result\n\
        - Hidden()\n\
        }\n\
        }\n\
        @enduml\n";

    fn unique_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "puml_cli_api_{}_{}_{}",
            tag,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run(file: &Path, out: &Path, diagram_type: &str) -> Result<(), String> {
        run_with_package(file, out, diagram_type, "Pkg_api")
    }

    fn run_with_package(
        file: &Path,
        out: &Path,
        diagram_type: &str,
        package: &str,
    ) -> Result<(), String> {
        let args = Args::parse_from([
            "puml_cli",
            "--file",
            file.to_str().unwrap(),
            "--source-name",
            "pkg/api.puml",
            "--diagram-type",
            diagram_type,
            "--api-output-file",
            out.join("public_api.trlc").to_str().unwrap(),
            "--api-package",
            package,
        ]);
        execute(&args, LogLevel::Warn).map_err(|e| e.to_string())
    }

    #[test]
    fn class_diagram_emits_api_method_records() {
        let dir = unique_dir("emit");
        let file = dir.join("api.puml");
        fs::write(&file, CLASS_DIAGRAM).unwrap();
        let out = dir.join("out");

        run(&file, &out, "class").unwrap();

        let trlc = fs::read_to_string(out.join("public_api.trlc")).unwrap();
        fs::remove_dir_all(&dir).ok();
        assert!(trlc.contains("package Pkg_api\n"), "got: {trlc}");
        assert!(trlc.contains("import ScoreReq\n"), "got: {trlc}");
        assert!(
            trlc.contains("ScoreReq.ApiMethod score_mw_Skeleton_OfferService {"),
            "got: {trlc}"
        );
        assert!(trlc.contains("diagram = \"pkg/api.puml\""), "got: {trlc}");
        assert!(
            trlc.contains(
                "signatures = [\"`Result score::mw::Skeleton::OfferService()`\", \
                 \"`Result score::mw::Skeleton::OfferService(int)`\"]"
            ),
            "got: {trlc}"
        );
        assert!(!trlc.contains("Hidden"), "got: {trlc}");
    }

    #[test]
    fn non_class_diagrams_are_rejected() {
        let dir = unique_dir("non_class");
        let file = dir.join("c.puml");
        fs::write(&file, "@startuml\ncomponent A <<component>>\n@enduml").unwrap();

        let result = run(&file, &dir.join("out"), "none");

        fs::remove_dir_all(&dir).ok();
        assert_eq!(
            result.unwrap_err(),
            "pkg/api.puml: the public API is collected from class diagrams, found a Component diagram"
        );
    }

    #[test]
    fn explicit_class_type_rejects_other_diagram_kinds() {
        let dir = unique_dir("explicit_type");
        let file = dir.join("c.puml");
        fs::write(&file, "@startuml\ncomponent A <<component>>\n@enduml").unwrap();

        let result = run(&file, &dir.join("out"), "class");

        fs::remove_dir_all(&dir).ok();
        let error = result.unwrap_err();
        assert!(
            error.starts_with(
                "pkg/api.puml: expected a Class diagram, found a Component diagram\n  Class parser error: "
            ),
            "{error}"
        );
    }

    #[test]
    fn package_must_be_a_trlc_identifier() {
        let dir = unique_dir("package");
        let file = dir.join("api.puml");
        fs::write(&file, CLASS_DIAGRAM).unwrap();

        let result = run_with_package(&file, &dir.join("out"), "class", "_pkg");

        fs::remove_dir_all(&dir).ok();
        assert!(result
            .unwrap_err()
            .starts_with("--api-package must be a TRLC identifier"));
    }

    #[test]
    fn colliding_record_names_fail_the_run() {
        let dir = unique_dir("collision");
        let file = dir.join("api.puml");
        fs::write(
            &file,
            "@startuml\nclass A {\n+ GetX()\n+ get_x()\n}\n@enduml\n",
        )
        .unwrap();

        let result = run(&file, &dir.join("out"), "class");

        fs::remove_dir_all(&dir).ok();
        assert!(result.unwrap_err().contains("A_get_x"));
    }

    #[test]
    fn api_flags_require_each_other() {
        assert!(
            Args::try_parse_from(["puml_cli", "--file", "a.puml", "--api-output-file", "out"])
                .is_err()
        );
        assert!(
            Args::try_parse_from(["puml_cli", "--file", "a.puml", "--api-package", "P"]).is_err()
        );
    }

    #[test]
    fn api_output_conflicts_with_fta_mode() {
        assert!(Args::try_parse_from([
            "puml_cli",
            "--file",
            "a.puml",
            "--fta-output-dir",
            "out",
            "--fta-package",
            "F",
            "--api-output-file",
            "out",
            "--api-package",
            "P",
        ])
        .is_err());
    }
}

#[cfg(test)]
mod deprecation_tests {
    use super::*;

    #[test]
    fn idmap_output_dir_is_accepted_but_deprecated() {
        let args =
            Args::try_parse_from(["puml_cli", "--file", "a.puml", "--idmap-output-dir", "d"])
                .expect("the deprecated flag stays accepted");

        let warnings = deprecation_warnings(&args);

        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("--idmap-output-dir is deprecated"));
        assert!(warnings[0].contains("diagram_links.json"));
    }

    #[test]
    fn no_deprecated_flag_gives_no_warning() {
        let args = Args::try_parse_from(["puml_cli", "--file", "a.puml"]).unwrap();

        assert!(deprecation_warnings(&args).is_empty());
    }
}
