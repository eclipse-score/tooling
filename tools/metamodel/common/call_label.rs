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

use common_types::TypeDescription;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CallParseErrorKind {
    UnclosedDelimiter,
    MismatchedDelimiter,
    UnclosedQuote,
    MissingArgument,
    TrailingText,
    InvalidCallSyntax,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallParseError {
    pub kind: CallParseErrorKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Argument {
    Value { value: TypeDescription },
    Placeholder {},
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ArgumentList {
    Listed { items: Vec<Argument> },
    Malformed(CallParseError),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallQualifier {
    pub name: TypeDescription,
}

impl CallQualifier {
    /// Last qualifier segment without trailing template arguments; no name resolution.
    pub fn unqualified_name(&self) -> &str {
        let mut name = self.name.raw_text.trim();
        while let Some(inner) = name.strip_suffix('>') {
            let mut angles = Vec::new();
            let mut delimiters = Vec::new();
            let mut mismatched = false;
            let mut quote = None;
            let mut escaped = false;
            for (index, character) in inner.char_indices() {
                if let Some(delimiter) = quote {
                    if escaped {
                        escaped = false;
                    } else if character == '\\' {
                        escaped = true;
                    } else if character == delimiter {
                        quote = None;
                    }
                    continue;
                }
                match character {
                    '\'' | '"' => quote = Some(character),
                    '(' | '[' | '{' => delimiters.push(character),
                    ')' | ']' | '}' => {
                        let opening = match character {
                            ')' => '(',
                            ']' => '[',
                            _ => '{',
                        };
                        if delimiters.pop() != Some(opening) {
                            mismatched = true;
                            break;
                        }
                    }
                    '<' if delimiters.is_empty() => angles.push(index),
                    '>' if delimiters.is_empty() => {
                        angles.pop();
                    }
                    _ => {}
                }
            }
            let open = if quote.is_none() && delimiters.is_empty() && !mismatched {
                angles.pop()
            } else {
                None
            };
            match open {
                Some(index) => name = inner[..index].trim_end(),
                None => break,
            }
        }
        name.rsplit([':', '.']).next().unwrap_or(name)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallLabel {
    pub raw_label: String,
    pub qualifier: Option<CallQualifier>,
    pub name: String,
    pub template_arguments: ArgumentList,
    pub arguments: ArgumentList,
    pub error: Option<CallParseError>,
}

impl CallLabel {
    pub fn has_errors(&self) -> bool {
        self.error.is_some()
            || matches!(self.template_arguments, ArgumentList::Malformed(_))
            || matches!(self.arguments, ArgumentList::Malformed(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualifier_unqualified_name_strips_scope_and_trailing_templates() {
        for (written, expected) in [
            ("ns::Proxy<Interface>", "Proxy"),
            ("ns::Proxy<T>", "Proxy"),
            ("a<b>::C<d<e>>", "C"),
            ("Proxy", "Proxy"),
            ("::outer::inner::Proxy", "Proxy"),
            ("outer::Proxy<ns::Payload>", "Proxy"),
            ("outer::Box<T>::Nested", "Nested"),
            ("outer::Box<T>::Nested<ns::Map<K, V>>", "Nested"),
            ("  ns::Proxy<T>  ", "Proxy"),
            ("ns.Proxy<T>", "Proxy"),
        ] {
            let qualifier = CallQualifier {
                name: written.into(),
            };
            assert_eq!(qualifier.unqualified_name(), expected);
        }
    }

    #[test]
    fn qualifier_unqualified_name_ignores_angles_in_literals_and_parentheses() {
        for written in [
            "Box<'>'>",
            "Box<'<'>",
            r#"Box<"a > b">"#,
            r#"Box<"a < b">"#,
            r#"Box<"a\" > b">"#,
            r#"Box<"a\" < b">"#,
            r#"Box<'\''>"#,
            r#"Box<"a\\", T>"#,
            "Box<(1 < 2)>",
            "Box<(2 > 1)>",
            "ns::Box<Map<T, (1 < 2)>>",
            "ns::Box<(1 < (2 > 0))>",
            "Box<values[1 > 0]>",
            "Box<values[1 < 0]>",
            "Box<Values{1 > 0}>",
            "Box<Values{1 < 0}>",
            "ns::Box<Map<T, Values{values[(1 > 0)]}>>",
            "Box<values[Values{(1 < 2), 2 > 0}]>",
            r#"Box<Values{values[1 > 0], "<", '>'}>"#,
        ] {
            let qualifier = CallQualifier {
                name: written.into(),
            };
            assert_eq!(qualifier.unqualified_name(), "Box", "{written}");
        }
    }
}
