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

//! The two things a tool reports: a [`Finding`] is a problem in the user's
//! input, a [`ToolError`] means the run itself broke.

use std::fmt::{self, Write};

pub use source_location::SourceLocation;

/// One problem in the user's input. Its `Display` is the text shown to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding(Box<FindingData>);

// Boxed in `Finding` so that `Result<_, Finding>` stays small.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FindingData {
    rule: &'static str,
    category: Option<&'static str>,
    /// Display-only context ahead of the title, such as the file the finding
    /// is about. Structured output carries it in the rule and the locations.
    prefix: String,
    title: String,
    content: Vec<Content>,
    fix: Option<String>,
    locations: Vec<SourceLocation>,
}

/// Whether `rule` is `<checker>.<kind>`, both lowercase words joined by `-`.
fn is_rule_id(rule: &str) -> bool {
    let is_name = |name: &str| {
        !name.is_empty()
            && name.split('-').all(|word| {
                !word.is_empty()
                    && word
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            })
    };
    matches!(rule.split_once('.'), Some((checker, kind)) if is_name(checker) && is_name(kind))
}

impl Finding {
    /// A finding whose text is `message` as given. `rule` identifies the kind
    /// of failure, `<checker>.<kind>`, for example `class-parser.syntax-error`;
    /// it is stable across releases.
    pub fn new(rule: &'static str, message: impl Into<String>) -> Self {
        debug_assert!(is_rule_id(rule), "{rule:?} is not <checker>.<kind>");
        Self(Box::new(FindingData {
            rule,
            category: None,
            prefix: String::new(),
            title: message.into(),
            content: Vec::new(),
            fix: None,
            locations: Vec::new(),
        }))
    }

    /// Adds a place the finding is about. It does not change the text.
    pub fn at(mut self, location: &SourceLocation) -> Self {
        self.0.locations.push(location.clone());
        self
    }

    /// [`Finding::at`] for any number of places, including none.
    pub fn at_all<'a>(mut self, locations: impl IntoIterator<Item = &'a SourceLocation>) -> Self {
        self.0.locations.extend(locations.into_iter().cloned());
        self
    }

    /// Puts `prefix` before the displayed title, and before any earlier
    /// prefix. Structured output leaves it out, see [`Finding::unprefixed`].
    pub fn prefixed(mut self, prefix: &str) -> Self {
        self.0.prefix.insert_str(0, prefix);
        self
    }

    /// The finding without its display prefix.
    pub fn unprefixed(&self) -> Self {
        let mut finding = self.clone();
        finding.0.prefix.clear();
        finding
    }

    /// Names `file` in the locations that lack one, adding a location without
    /// a line if there is none.
    pub fn in_file(mut self, file: &str) -> Self {
        if self.0.locations.is_empty() {
            self.0.locations.push(SourceLocation::new(file, 0));
        }
        for location in &mut self.0.locations {
            if location.file.is_empty() {
                location.file = file.into();
            }
        }
        self
    }

    /// Keeps only the file of each location: the line is not known to be right.
    pub fn at_file_level(mut self) -> Self {
        for location in &mut self.0.locations {
            *location = SourceLocation::new(location.file.clone(), 0);
        }
        self
    }

    /// Replaces the file of each location for which `path_of` knows a path.
    pub fn with_paths(mut self, path_of: impl Fn(&str) -> Option<String>) -> Self {
        for location in &mut self.0.locations {
            if let Some(path) = path_of(&location.file) {
                location.file = path.into();
            }
        }
        self
    }

    pub fn rule(&self) -> &'static str {
        self.0.rule
    }

    pub fn title(&self) -> &str {
        &self.0.title
    }

    /// What to do about it, if the finding says.
    pub fn fix(&self) -> Option<&str> {
        self.0.fix.as_deref()
    }

    pub fn locations(&self) -> &[SourceLocation] {
        &self.0.locations
    }

    /// The first line of the text: the category and the title. Without a
    /// title, the category is followed by the first line of the content.
    pub fn headline(&self) -> String {
        let text = self.to_string();
        let mut lines = text.lines();
        let first = lines.next().unwrap_or_default();
        match lines.next() {
            Some(next) if self.0.category.is_some() && self.0.title.is_empty() => {
                format!("{first} {}", next.trim())
            }
            _ => first.to_string(),
        }
    }

    /// Whether the rendered text contains `needle`.
    pub fn contains(&self, needle: &str) -> bool {
        self.to_string().contains(needle)
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lead = format!("{}{}", self.0.prefix, self.0.title);
        let mut text = match (self.0.category, lead.trim_end().is_empty()) {
            (Some(category), true) => format!("[{category}]"),
            (Some(category), false) => format!("[{category}] {}", lead.trim_end()),
            (None, _) => lead,
        };
        let fix = self
            .0
            .fix
            .iter()
            .map(|fix| Content::Field("Fix".to_string(), fix.clone()));
        let content: Vec<Content> = self.0.content.iter().cloned().chain(fix).collect();
        render_content(&mut text, &content, 2);
        f.write_str(&text)
    }
}

/// The findings as a numbered list, each number prefixed with `indent`.
pub fn render_list(findings: &[Finding], indent: &str) -> String {
    findings
        .iter()
        .enumerate()
        .map(|(i, finding)| format!("{indent}[{}] {finding}", i + 1))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// [`render_list`] under `headline`.
pub fn render_report(headline: &str, findings: &[Finding]) -> String {
    format!("{headline}\n\n{}", render_list(findings, "  "))
}

/// Implemented by the typed errors that describe a problem in the user's input.
pub trait ToFinding {
    fn to_finding(&self) -> Finding;

    /// What stops the run: the finding, or a [`ToolError::Internal`] for an
    /// error that means a bug in the tool.
    fn to_failure(&self) -> Failure {
        self.to_finding().into()
    }
}

/// The run itself broke; nothing the author of a diagram can fix.
#[derive(Debug)]
pub enum ToolError {
    Io {
        context: String,
        source: std::io::Error,
    },
    /// An input of the tool is unreadable or malformed.
    Input(String),
    /// The command line is inconsistent.
    Usage(String),
    /// A broken invariant of the tool.
    Internal(String),
}

impl ToolError {
    pub fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { context, source } => write!(f, "{context}: {source}"),
            Self::Input(message) | Self::Usage(message) => f.write_str(message),
            Self::Internal(message) => write!(f, "internal error: {message}"),
        }
    }
}

impl std::error::Error for ToolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Why a run did not succeed.
#[derive(Debug)]
pub enum Failure {
    Finding(Finding),
    /// Several problems, listed under `headline`.
    Findings {
        headline: String,
        findings: Vec<Finding>,
    },
    Tool(ToolError),
}

impl From<Finding> for Failure {
    fn from(finding: Finding) -> Self {
        Self::Finding(finding)
    }
}

impl From<ToolError> for Failure {
    fn from(error: ToolError) -> Self {
        Self::Tool(error)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Finding(finding) => finding.fmt(f),
            Self::Findings { headline, findings } => {
                f.write_str(&render_report(headline, findings))
            }
            Self::Tool(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Failure {}

fn uppercase_first_char(value: impl Into<String>) -> String {
    let mut value = value.into();

    if let Some((index, first_char)) = value.char_indices().next() {
        let upper = first_char.to_uppercase().to_string();
        value.replace_range(index..index + first_char.len_utf8(), &upper);
    }

    value
}

fn normalize_sentence_case(value: impl Into<String>) -> String {
    let mut value = uppercase_first_char(value);

    if !value.ends_with('.') {
        value.push('.');
    }

    value
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    Field(String, String),
    Section(ErrorSection),
    Table(Vec<Vec<String>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorSection {
    title: String,
    content: Vec<Content>,
}

impl ErrorSection {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            content: Vec::new(),
        }
    }

    pub fn field(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.content
            .push(Content::Field(uppercase_first_char(key), value.into()));
        self
    }

    pub fn section(mut self, section: ErrorSection) -> Self {
        self.content.push(Content::Section(section));
        self
    }

    pub fn table<const N: usize>(
        mut self,
        headers: [&str; N],
        rows: impl IntoIterator<Item = [String; N]>,
    ) -> Self {
        self.content.push(table_content(headers, rows));
        self
    }
}

fn table_content<const N: usize>(
    headers: [&str; N],
    rows: impl IntoIterator<Item = [String; N]>,
) -> Content {
    Content::Table(
        std::iter::once(headers.map(str::to_string).to_vec())
            .chain(rows.into_iter().map(|row| row.to_vec()))
            .collect(),
    )
}

fn render_content(message: &mut String, content: &[Content], indent: usize) {
    let label_width = content
        .iter()
        .filter_map(|item| match item {
            Content::Field(key, _) => Some(key.len()),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let mut previous_group = false;
    for (index, item) in content.iter().enumerate() {
        let group = !matches!(item, Content::Field(..));
        if index > 0 && (group || previous_group) {
            message.push('\n');
        }
        match item {
            Content::Field(key, value) => {
                write!(message, "\n{:indent$}{key:label_width$} : {value}", "")
                    .expect("writing to String cannot fail");
            }
            Content::Section(section) => {
                write!(message, "\n{:indent$}{}", "", section.title)
                    .expect("writing to String cannot fail");
                render_content(message, &section.content, indent + 2);
            }
            Content::Table(rows) => {
                let widths = (0..rows[0].len())
                    .map(|column| {
                        rows.iter()
                            .map(|row| row[column].chars().count())
                            .max()
                            .unwrap_or(0)
                    })
                    .collect::<Vec<_>>();
                for row in rows {
                    write!(message, "\n{:indent$}", "").expect("writing to String cannot fail");
                    for (column, value) in row.iter().enumerate() {
                        if column > 0 {
                            message.push_str(" | ");
                        }
                        if column + 1 == row.len() {
                            message.push_str(value);
                        } else {
                            write!(message, "{value:width$}", width = widths[column])
                                .expect("writing to String cannot fail");
                        }
                    }
                }
            }
        }
        previous_group = group;
    }
}

/// Builds a finding with a title, aligned fields, tables and a fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorBuilder {
    finding: Finding,
}

impl ErrorBuilder {
    /// See [`Finding::new`] for `rule`.
    pub fn new(rule: &'static str) -> Self {
        Self {
            finding: Finding::new(rule, String::new()),
        }
    }

    /// The tag shown in brackets before the title.
    pub fn category(mut self, category: impl Into<&'static str>) -> Self {
        self.finding.0.category = Some(category.into());
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.finding.0.title = normalize_sentence_case(title);
        self
    }

    pub fn field(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.finding
            .0
            .content
            .push(Content::Field(uppercase_first_char(key), value.into()));
        self
    }

    pub fn section(mut self, section: ErrorSection) -> Self {
        self.finding.0.content.push(Content::Section(section));
        self
    }

    pub fn table<const N: usize>(
        mut self,
        headers: [&str; N],
        rows: impl IntoIterator<Item = [String; N]>,
    ) -> Self {
        self.finding.0.content.push(table_content(headers, rows));
        self
    }

    pub fn fix(mut self, fix: impl Into<String>) -> Self {
        self.finding.0.fix = Some(normalize_sentence_case(fix));
        self
    }

    pub fn suggest(
        self,
        original_name: &str,
        suggestion_subject: Option<&str>,
        suggested_name: &str,
    ) -> Self {
        let suggestion_text = match suggestion_subject {
            Some(suggestion_subject) => {
                format!("Did you mean {suggestion_subject} \"{suggested_name}\"?")
            }
            None => format!("Did you mean \"{suggested_name}\"?"),
        };

        self.field(
            format!("suggestion for \"{original_name}\""),
            suggestion_text,
        )
    }

    /// See [`Finding::at`].
    pub fn at(mut self, location: &SourceLocation) -> Self {
        self.finding = self.finding.at(location);
        self
    }

    /// See [`Finding::at_all`].
    pub fn at_all<'a>(mut self, locations: impl IntoIterator<Item = &'a SourceLocation>) -> Self {
        self.finding = self.finding.at_all(locations);
        self
    }

    pub fn build(self) -> Finding {
        self.finding
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggest_formats_message_with_subject() {
        let finding = ErrorBuilder::new("test.rule")
            .category("Naming")
            .suggest("Srvce", Some("class"), "Service")
            .build();

        assert_eq!(
            finding.to_string(),
            "[Naming]\n  Suggestion for \"Srvce\" : Did you mean class \"Service\"?"
        );
    }

    #[test]
    fn suggest_formats_message_without_subject() {
        let finding = ErrorBuilder::new("test.rule")
            .category("Naming")
            .suggest("Srvce", None, "Service")
            .build();

        assert_eq!(
            finding.to_string(),
            "[Naming]\n  Suggestion for \"Srvce\" : Did you mean \"Service\"?"
        );
    }

    #[test]
    fn fix_is_the_last_field_and_aligned_with_the_others() {
        let finding = ErrorBuilder::new("test.rule")
            .category("Design")
            .title("something is wrong")
            .fix("change it")
            .field("a long label", "value")
            .build();

        assert_eq!(
            finding.to_string(),
            "[Design] Something is wrong.\n  A long label : value\n  Fix          : Change it."
        );
    }

    #[test]
    fn plain_finding_renders_its_message_verbatim() {
        let finding = Finding::new("test.rule", "no trailing dot added");

        assert_eq!(finding.to_string(), "no trailing dot added");
        assert_eq!(finding.rule(), "test.rule");
    }

    #[test]
    fn locations_are_recorded_without_changing_the_text() {
        let location = SourceLocation::new("a.puml", 3);

        let finding = Finding::new("test.rule", "message").at(&location);

        assert_eq!(finding.locations(), [location]);
        assert_eq!(finding.to_string(), "message");
    }

    #[test]
    fn with_paths_replaces_only_known_files() {
        let finding = Finding::new("test.rule", "message")
            .at(&SourceLocation::new("a.puml", 3))
            .at(&SourceLocation::new("b.puml", 4))
            .with_paths(|name| (name == "a.puml").then(|| "pkg/a.puml".to_string()));

        assert_eq!(
            finding.locations(),
            [
                SourceLocation::new("pkg/a.puml", 3),
                SourceLocation::new("b.puml", 4),
            ]
        );
    }

    #[test]
    fn at_file_level_drops_lines_and_columns() {
        let finding = Finding::new("test.rule", "message")
            .at(&SourceLocation::new("a.puml", 3).with_column(4))
            .at_file_level();

        assert_eq!(finding.locations(), [SourceLocation::new("a.puml", 0)]);
    }

    #[test]
    fn a_prefix_is_displayed_after_the_category_but_not_in_the_unprefixed_text() {
        let finding = ErrorBuilder::new("test.rule")
            .category("Design")
            .title("something is wrong")
            .build()
            .prefixed("in a.puml: ")
            .prefixed("Resolve error: ");

        assert_eq!(
            finding.to_string(),
            "[Design] Resolve error: in a.puml: Something is wrong."
        );
        assert_eq!(
            finding.unprefixed().to_string(),
            "[Design] Something is wrong."
        );
    }

    #[test]
    fn headline_of_a_prefixed_finding_without_a_title_continues_with_the_content() {
        let finding = ErrorBuilder::new("test.rule")
            .category("Naming")
            .suggest("Srvce", None, "Service")
            .build()
            .prefixed("in a.puml: ");

        assert_eq!(
            finding.headline(),
            "[Naming] in a.puml: Suggestion for \"Srvce\" : Did you mean \"Service\"?"
        );
    }

    #[test]
    fn render_list_numbers_the_findings() {
        let findings = [Finding::new("a.b", "first"), Finding::new("a.c", "second")];

        assert_eq!(render_list(&findings, "  "), "  [1] first\n\n  [2] second");
    }

    #[test]
    fn io_error_names_its_context() {
        let error = ToolError::io("Failed to write x", std::io::Error::other("disk full"));

        assert_eq!(error.to_string(), "Failed to write x: disk full");
    }

    #[test]
    fn headline_is_the_first_line_and_fix_is_kept_apart() {
        let finding = ErrorBuilder::new("test.rule")
            .category("Design")
            .title("something is wrong")
            .field("name", "x")
            .fix("change it")
            .build();

        assert_eq!(finding.headline(), "[Design] Something is wrong.");
        assert_eq!(finding.fix(), Some("Change it."));
    }

    #[test]
    fn headline_without_a_title_continues_with_the_content() {
        let finding = ErrorBuilder::new("test.rule")
            .category("Naming")
            .suggest("Srvce", None, "Service")
            .build();

        assert_eq!(
            finding.headline(),
            "[Naming] Suggestion for \"Srvce\" : Did you mean \"Service\"?"
        );
    }

    #[test]
    fn rule_ids_are_a_checker_and_a_kind() {
        assert!(is_rule_id("class-parser.syntax-error"));
        assert!(is_rule_id("fta.missing-argument"));
        assert!(!is_rule_id("syntax-error"));
        assert!(!is_rule_id("Class-parser.syntax-error"));
        assert!(!is_rule_id("class_parser.syntax-error"));
        assert!(!is_rule_id("a..b"));
        assert!(!is_rule_id("a.b.c"));
        assert!(!is_rule_id("a.-b"));
    }
}
