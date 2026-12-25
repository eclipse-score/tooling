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

//! Parsed label data; `raw_label` is the sole message text source.

use common_types::{QualifiedTypeName, TypeDescription, TypeNameSegment};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ArgumentList {
    Listed { items: Vec<TypeDescription> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallQualifier {
    pub raw_text: String,
    pub name: QualifiedTypeName,
}

impl CallQualifier {
    pub fn unqualified_name(&self) -> &str {
        match self.name.segments.last() {
            Some(TypeNameSegment::Identifier(name) | TypeNameSegment::Template { name, .. }) => {
                name
            }
            None => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallLabel {
    pub raw_label: String,
    pub qualifier: Option<CallQualifier>,
    pub method_name: String,
    pub template_arguments: ArgumentList,
    pub arguments: ArgumentList,
}

#[cfg(test)]
mod tests {
    use super::*;
    use common_types::TypeArgument;

    #[test]
    fn qualifier_unqualified_name_uses_last_structural_segment() {
        for (segments, expected) in [
            (vec![], ""),
            (vec!["Proxy".into()], "Proxy"),
            (vec!["outer".into(), "Nested".into()], "Nested"),
            (
                vec![
                    "outer".into(),
                    TypeNameSegment::Template {
                        name: "Box".into(),
                        arguments: vec![TypeArgument::Value(r#"Map<T, ">">"#.into())],
                    },
                ],
                "Box",
            ),
            (
                vec![TypeNameSegment::Template {
                    name: "Empty".into(),
                    arguments: vec![],
                }],
                "Empty",
            ),
        ] {
            let qualifier = CallQualifier {
                raw_text: "unrelated spelling".into(),
                name: QualifiedTypeName {
                    segments,
                    is_global: true,
                },
            };
            assert_eq!(qualifier.unqualified_name(), expected);
        }
    }
}
