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

use std::path::Path;
use std::{fmt, rc::Rc};

use serde::{Deserialize, Serialize};

/// A place in a source file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub struct SourceLocation {
    pub file: Rc<str>,
    pub line: u32,
    /// 1-based; only parse errors know it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
}

impl SourceLocation {
    pub fn new(file: impl Into<Rc<str>>, line: u32) -> Self {
        Self {
            file: file.into(),
            line,
            column: None,
        }
    }

    pub fn with_column(mut self, column: u32) -> Self {
        self.column = Some(column);
        self
    }

    fn display_file(&self) -> String {
        let file_path = Path::new(self.file.as_ref());

        if file_path.is_absolute() {
            if let Ok(cwd) = std::env::current_dir() {
                if let Ok(relative) = file_path.strip_prefix(&cwd) {
                    return normalize_source_path(relative.to_string_lossy().as_ref());
                }
            }

            // TODO: Do not store that absolute sandbox path as the source
            // location. Source locations should be stable across actions, for
            // example repo-relative.
            if let Some(relative) = strip_bazel_execroot_prefix(self.file.as_ref()) {
                return relative;
            }
        }

        normalize_source_path(self.file.as_ref())
    }

    pub fn display(&self) -> (String, u32) {
        (self.display_file(), self.line)
    }
}

fn normalize_source_path(path: &str) -> String {
    path.strip_prefix("./").unwrap_or(path).to_string()
}

fn strip_bazel_execroot_prefix(path: &str) -> Option<String> {
    let (_, relative) = path.split_once("/execroot/_main/")?;
    Some(normalize_source_path(relative))
}

impl fmt::Display for SourceLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.display_file(), self.line)
    }
}

#[cfg(test)]
mod tests {
    use super::SourceLocation;

    #[test]
    fn display_uses_workspace_relative_path_for_absolute_file() {
        let cwd = std::env::current_dir().expect("cwd must exist");
        let abs = cwd.join("tools/metamodel/common/source_location.rs");
        let location = SourceLocation::new(abs.to_string_lossy().to_string(), 7);

        assert_eq!(
            location.to_string(),
            "tools/metamodel/common/source_location.rs:7"
        );
    }

    #[test]
    fn display_keeps_relative_path() {
        let location = SourceLocation::new("relative/path.puml", 3);
        assert_eq!(location.to_string(), "relative/path.puml:3");
    }

    #[test]
    fn display_strips_dot_slash_prefix() {
        let location = SourceLocation::new("./relative/path.puml", 9);
        assert_eq!(location.to_string(), "relative/path.puml:9");
    }

    #[test]
    fn equality_ordering_and_hash_agree_on_the_column() {
        let plain = SourceLocation::new("a.puml", 3);
        let with_column = plain.clone().with_column(7);

        assert_ne!(plain, with_column);
        assert_eq!(plain.cmp(&with_column), std::cmp::Ordering::Less);
        let places: std::collections::HashSet<_> = [plain, with_column].into_iter().collect();
        assert_eq!(places.len(), 2);
    }
}
