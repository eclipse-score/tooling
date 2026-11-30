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

//! Method name of a sequence message label.

const CALL_OPERATOR: &str = "operator()";

/// Method name of a sequence message label, without the argument list.
/// The call operator keeps its parentheses, as in the class diagrams.
pub fn extract_method_name(method: &str) -> &str {
    let method = method.trim();
    if method.starts_with(CALL_OPERATOR) {
        return CALL_OPERATOR;
    }

    method.split('(').next().unwrap_or(method).trim()
}

/// Normalized arguments of a sequence message label. `None` when the label
/// has no argument list, an empty one (`()`) or an unbalanced one.
pub fn extract_call_arguments(label: &str) -> Option<Vec<String>> {
    let label = label.trim();
    let rest = label[extract_method_name(label).len()..].trim_start();
    let inner = rest.strip_prefix('(')?;
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut arguments = Vec::new();
    let mut current = String::new();
    for character in inner.chars() {
        if let Some(open) = quote {
            current.push(character);
            if character == open {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '(' | '<' | '[' | '{' => depth += 1,
            ')' if depth == 0 => {
                arguments.push(std::mem::take(&mut current));
                let arguments: Vec<String> =
                    arguments.iter().map(|a| normalize_argument(a)).collect();
                return (!(arguments.len() == 1 && arguments[0].is_empty())).then_some(arguments);
            }
            ')' | '>' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                arguments.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(character);
    }
    None
}

fn normalize_argument(argument: &str) -> String {
    let argument = argument.trim();
    if super::type_names::contains_literal(argument) {
        return argument.to_string();
    }
    super::type_names::normalize_type_spelling(
        &argument.split_whitespace().collect::<Vec<_>>().join(" "),
    )
    .replace(" <", "<")
    .replace("< ", "<")
    .replace(" >", ">")
    .replace(" ::", "::")
    .replace(":: ", "::")
    .replace(", ", ",")
}

/// Both argument lists are written and differ in count or in an argument.
pub fn arguments_conflict(a: Option<&[String]>, b: Option<&[String]>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    a.len() != b.len() || a.iter().zip(b).any(|(a, b)| !same_argument(a, b))
}

/// Arguments are equal when one is the other, or the other with a scope
/// (`Mode::kSet`) or a type (`HandleType handle`) in front. A bare `*` or `&`
/// in front is an operator, not a type.
fn same_argument(a: &str, b: &str) -> bool {
    let qualified = |long: &str, short: &str| {
        long.strip_suffix(short).is_some_and(|prefix| {
            prefix.ends_with([' ', '&', '*', ':'])
                && prefix.chars().any(char::is_alphanumeric)
                && prefix.chars().all(|c| {
                    c.is_alphanumeric()
                        || matches!(c, '_' | ':' | '<' | '>' | ',' | '&' | '*' | ' ')
                })
        })
    };
    a == b || qualified(a, b) || qualified(b, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_method_name_strips_the_argument_list() {
        assert_eq!(extract_method_name("Run(int x)"), "Run");
        assert_eq!(extract_method_name(" Run "), "Run");
        assert_eq!(extract_method_name("Run"), "Run");
    }

    #[test]
    fn extract_method_name_keeps_the_call_operator() {
        assert_eq!(extract_method_name("operator()"), "operator()");
        assert_eq!(extract_method_name("operator()(int x)"), "operator()");
        assert_eq!(extract_method_name("operator<(int x)"), "operator<");
    }

    fn arguments(label: &str) -> Option<Vec<String>> {
        extract_call_arguments(label)
    }

    #[test]
    fn extract_call_arguments_splits_top_level_commas() {
        assert_eq!(
            arguments("Create(HandleType, ProxyBinding &, Map<A, B>, f(x, y))"),
            Some(vec![
                "HandleType".to_string(),
                "ProxyBinding&".to_string(),
                "Map<A,B>".to_string(),
                "f(x,y)".to_string(),
            ])
        );
        assert_eq!(
            arguments("Log(\"a, b\")"),
            Some(vec!["\"a, b\"".to_string()])
        );
        assert_eq!(
            arguments("operator()(int x)"),
            Some(vec!["int x".to_string()])
        );
    }

    #[test]
    fn extract_call_arguments_is_none_without_arguments() {
        assert_eq!(arguments("Get"), None);
        assert_eq!(arguments("Get()"), None);
        assert_eq!(arguments("Get( )"), None);
        assert_eq!(arguments("Get(x"), None);
    }

    #[test]
    fn arguments_conflict_only_when_both_are_written_and_differ() {
        let set = arguments("C(h, ::score::impl::kSet)");
        let short = arguments("C(h, kSet)");
        let get = arguments("C(h, kGet)");
        let fewer = arguments("C(h)");

        assert!(!arguments_conflict(set.as_deref(), short.as_deref()));
        assert!(arguments_conflict(set.as_deref(), get.as_deref()));
        assert!(arguments_conflict(set.as_deref(), fewer.as_deref()));
        assert!(!arguments_conflict(set.as_deref(), None));
        assert!(!arguments_conflict(None, get.as_deref()));
    }

    #[test]
    fn arguments_with_a_type_in_front_equal_the_bare_name() {
        let declared = arguments("Create(HandleType handle, const Mode& mode, int *p)");

        assert!(!arguments_conflict(
            declared.as_deref(),
            arguments("Create(handle, mode, p)").as_deref()
        ));
        assert!(arguments_conflict(
            declared.as_deref(),
            arguments("Create(other, mode, p)").as_deref()
        ));
        assert!(arguments_conflict(
            arguments("Add(a + b)").as_deref(),
            arguments("Add(b)").as_deref()
        ));
        assert!(arguments_conflict(
            arguments("Use(*p)").as_deref(),
            arguments("Use(p)").as_deref()
        ));
    }

    #[test]
    fn dots_in_values_are_not_scope_separators() {
        assert!(arguments_conflict(
            arguments("Set(1.5)").as_deref(),
            arguments("Set(5)").as_deref()
        ));
        assert!(arguments_conflict(
            arguments("Set(cfg.timeout)").as_deref(),
            arguments("Set(timeout)").as_deref()
        ));
    }

    #[test]
    fn extract_call_arguments_normalizes_types_and_keeps_literals() {
        assert_eq!(
            arguments("Set(::std::string &, const T *, \"std::x\", 'a')"),
            Some(vec![
                "string&".to_string(),
                "const T*".to_string(),
                "\"std::x\"".to_string(),
                "'a'".to_string(),
            ])
        );
    }
}
