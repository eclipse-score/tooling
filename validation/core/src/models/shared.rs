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

//! Shared helper types used across the split validation models.

use crate::Finding;
use crate::{ErrorBuilder, ErrorCategory};
use source_location::SourceLocation;

/// Composite key: `(design_name, full_parent_design_path)` (lowercased).
/// The parent is `None` for top-level entities.
pub type EntityKey = (String, Option<String>);

pub(super) fn entity_path(key: &EntityKey) -> String {
    let (design_name, parent_path) = key;
    match parent_path {
        Some(parent) => format!("{parent}.{design_name}"),
        None => design_name.clone(),
    }
}

/// The `BUILD` file of the package of the Bazel `label`, as Bazel names a file
/// of the workspace (`pkg/BUILD`) or of an external repository
/// (`../repo/pkg/BUILD`). `None` if the label names no package.
pub(crate) fn bazel_label_location(label: &str) -> Option<SourceLocation> {
    let (repository, rest) = label.split_once("//")?;
    let package = rest.split(':').next().unwrap_or(rest);
    let repository = repository.trim_start_matches('@');
    let file = match (repository.is_empty(), package.is_empty()) {
        (true, true) => "BUILD".to_string(),
        (true, false) => format!("{package}/BUILD"),
        (false, true) => format!("../{repository}/BUILD"),
        (false, false) => format!("../{repository}/{package}/BUILD"),
    };
    Some(SourceLocation::new(file, 0))
}

/// Extract the target name from a Bazel label like `@//path/to/package:target`
/// -> `"target"`. Returns the full label unchanged if it contains no colon.
/// Returns `Err` if the extracted name is empty.
pub(super) fn label_short_name(label: &str) -> Result<&str, Finding> {
    let name = label.rsplit_once(':').map(|(_, n)| n).unwrap_or(label);
    if name.is_empty() {
        return Err(ErrorBuilder::new("bazel-architecture.invalid-label")
            .category(ErrorCategory::Design)
            .title(format!("Bazel label \"{label}\" does not define a target."))
            .field("bazel label", format!("\"{label}\""))
            .fix(format!(
                "add a target name after ':' in Bazel label \"{label}\""
            ))
            .at_all(&bazel_label_location(label))
            .build());
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_of(label: &str) -> Option<String> {
        bazel_label_location(label).map(|place| place.file.to_string())
    }

    #[test]
    fn a_label_is_located_at_the_build_file_of_its_package() {
        assert_eq!(file_of("//pkg/sub:name").as_deref(), Some("pkg/sub/BUILD"));
        assert_eq!(file_of("@//pkg:name").as_deref(), Some("pkg/BUILD"));
        assert_eq!(file_of("@@//pkg:name").as_deref(), Some("pkg/BUILD"));
        assert_eq!(file_of("//:name").as_deref(), Some("BUILD"));
    }

    #[test]
    fn a_label_of_an_external_repository_is_located_below_it() {
        assert_eq!(
            file_of("@repo//pkg:name").as_deref(),
            Some("../repo/pkg/BUILD")
        );
        assert_eq!(file_of("@@repo+//:name").as_deref(), Some("../repo+/BUILD"));
    }

    #[test]
    fn a_label_without_a_package_has_no_location() {
        assert_eq!(file_of("name"), None);
        assert_eq!(file_of(":name"), None);
    }
}
