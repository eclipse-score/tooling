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

/// A sequence message label split into `Qualifier::name(arguments)`.
struct LabelParts<'a> {
    /// Text before the last top-level `::`, e.g. `Proxy<Interface>`.
    qualifier: Option<&'a str>,
    name: &'a str,
    /// Argument list and anything after the name.
    rest: &'a str,
}

fn is_operator_name(text: &str) -> bool {
    text.strip_prefix("operator").is_some_and(|after| {
        !after.starts_with(|character: char| character.is_alphanumeric() || character == '_')
    })
}

fn split_label(label: &str) -> LabelParts<'_> {
    let label = label.trim();
    let mut name_start = 0;
    let mut qualifier_end = None;
    let mut depth = 0usize;
    let mut skip_until = 0;
    for (index, character) in label.char_indices() {
        if index < skip_until {
            continue;
        }
        if depth == 0 && index == name_start && is_operator_name(&label[index..]) {
            break;
        }
        match character {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            '(' if depth == 0 => break,
            ':' if depth == 0 && label[index..].starts_with("::") => {
                qualifier_end = Some(index);
                name_start = index + 2;
                skip_until = name_start;
            }
            _ => {}
        }
    }

    let tail = &label[name_start..];
    let name_length = if tail.trim_start().starts_with(CALL_OPERATOR) {
        tail.len() - tail.trim_start().len() + CALL_OPERATOR.len()
    } else {
        tail.find('(').unwrap_or(tail.len())
    };
    LabelParts {
        qualifier: qualifier_end
            .map(|end| label[..end].trim())
            .filter(|qualifier| !qualifier.is_empty()),
        name: tail[..name_length].trim(),
        rest: &tail[name_length..],
    }
}

/// Method name of a sequence message label, without qualifier and argument
/// list. The call operator keeps its parentheses, as in the class diagrams.
pub fn extract_method_name(method: &str) -> &str {
    split_label(method).name
}

/// Written qualifier of a sequence message label (`Proxy<Interface>` in
/// `Proxy<Interface>::Create(Handle)`), if any.
pub fn extract_method_qualifier(method: &str) -> Option<&str> {
    split_label(method).qualifier
}

/// The label as written, without the argument list.
pub fn extract_qualified_method_name(method: &str) -> &str {
    let label = method.trim();
    let parts = split_label(label);
    label[..label.len() - parts.rest.len()].trim_end()
}

/// Name an interface is known by: the last segment of `qualifier` without
/// template arguments, so `ns::Proxy<Interface>` names `Proxy`.
pub fn qualifier_interface_name(qualifier: &str) -> &str {
    let mut name = qualifier.trim();
    while let Some(inner) = name.strip_suffix('>') {
        let mut depth = 1usize;
        let open = inner.char_indices().rev().find_map(|(index, character)| {
            match character {
                '>' => depth += 1,
                '<' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(index)
        });
        match open {
            Some(index) => name = inner[..index].trim_end(),
            None => break,
        }
    }
    name.rsplit([':', '.']).next().unwrap_or(name)
}

/// Normalized arguments of a sequence message label. `None` when the label
/// has no argument list, an empty one (`()`) or an unbalanced one.
pub fn extract_call_arguments(label: &str) -> Option<Vec<String>> {
    let inner = split_label(label).rest.trim_start().strip_prefix('(')?;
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

/// Parse a call's argument list, splitting only on top-level commas. A `<`
/// opens a template argument list only directly after a name, so that
/// `a < b` is a comparison. Returns `None` when the label has no parseable
/// argument list or only the `...` placeholder; an empty list is `Some([])`.
pub fn parse_call_arguments(method: &str) -> Option<Vec<String>> {
    let normalized = method.replace("\\n", " ").replace(['\n', '\r'], " ");
    let method = normalized.trim();
    let open = method.find('(')?;
    let close = method.rfind(')')?;
    if close < open || !method[close + 1..].trim().is_empty() {
        return None;
    }

    let contents = method[open + 1..close].trim();
    if contents.is_empty() {
        return Some(Vec::new());
    }
    if contents == "..." {
        return None;
    }

    let mut arguments = Vec::new();
    let mut delimiters = Vec::new();
    let mut quote = None;
    let mut escaped = false;
    let mut start = 0;
    for (index, character) in contents.char_indices() {
        if let Some(active_quote) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == active_quote {
                quote = None;
            }
            continue;
        }

        match character {
            '\'' | '"' => quote = Some(character),
            '(' | '[' | '{' => delimiters.push(character),
            '<' if contents[..index]
                .ends_with(|previous: char| previous.is_alphanumeric() || previous == '_') =>
            {
                delimiters.push(character);
            }
            ')' | ']' | '}' => {
                let expected = match character {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if delimiters.pop() != Some(expected) {
                    return None;
                }
            }
            '>' if delimiters.last() == Some(&'<') => {
                delimiters.pop();
            }
            ',' if delimiters.is_empty() => {
                let argument = contents[start..index].trim();
                if argument.is_empty() {
                    return None;
                }
                arguments.push(argument.to_string());
                start = index + character.len_utf8();
            }
            _ => {}
        }
    }
    if quote.is_some() || !delimiters.is_empty() {
        return None;
    }
    let argument = contents[start..].trim();
    if argument.is_empty() {
        return None;
    }
    arguments.push(argument.to_string());
    Some(arguments)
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

    #[test]
    fn extract_method_name_drops_the_qualifier() {
        assert_eq!(extract_method_name("Proxy::Create(Handle)"), "Create");
        assert_eq!(
            extract_method_name("Proxy<Interface>::Create(Handle)"),
            "Create"
        );
        assert_eq!(
            extract_method_name("ns::Proxy<a::B, void(int)>::Create"),
            "Create"
        );
        assert_eq!(extract_method_name("::Create()"), "Create");
        assert_eq!(extract_method_name("Foo::operator()(int x)"), "operator()");
        assert_eq!(extract_method_name("Foo::operator<(int x)"), "operator<");
        assert_eq!(extract_method_name("Register(std::move(cb))"), "Register");
    }

    #[test]
    fn qualifier_and_written_name_are_kept_apart() {
        assert_eq!(
            extract_method_qualifier("ns::Proxy<Interface>::Create(Handle)"),
            Some("ns::Proxy<Interface>")
        );
        assert_eq!(extract_method_qualifier("Create(Handle)"), None);
        assert_eq!(extract_method_qualifier("::Create()"), None);
        assert_eq!(
            extract_qualified_method_name("Proxy<Interface>::Create(Handle)"),
            "Proxy<Interface>::Create"
        );
        assert_eq!(qualifier_interface_name("ns::Proxy<Interface>"), "Proxy");
        assert_eq!(qualifier_interface_name("a<b>::C<d<e>>"), "C");
        assert_eq!(qualifier_interface_name("Proxy"), "Proxy");
    }

    #[test]
    fn extract_call_arguments_ignores_the_qualifier() {
        assert_eq!(
            arguments("Proxy<Interface>::Create(HandleType, Map<A, B>)"),
            Some(vec!["HandleType".to_string(), "Map<A,B>".to_string()])
        );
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

    #[test]
    fn parse_call_arguments_splits_top_level_commas_only() {
        assert_eq!(
            parse_call_arguments("Register(first, make_pair(a, b), Type<x, y>{})"),
            Some(vec![
                "first".to_string(),
                "make_pair(a, b)".to_string(),
                "Type<x, y>{}".to_string()
            ])
        );
    }

    #[test]
    fn parse_call_arguments_normalizes_multiline_labels_and_placeholders() {
        assert_eq!(
            parse_call_arguments("Register(a,\\n b)"),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        assert_eq!(parse_call_arguments("Register(...)"), None);
        assert_eq!(parse_call_arguments("Register()"), Some(Vec::new()));
        assert_eq!(parse_call_arguments("Register"), None);
    }

    #[test]
    fn parse_call_arguments_treats_spaced_angle_brackets_as_comparisons() {
        assert_eq!(
            parse_call_arguments("Register(a < b, c > d)"),
            Some(vec!["a < b".to_string(), "c > d".to_string()])
        );
    }

    #[test]
    fn parse_call_arguments_rejects_malformed_lists() {
        assert_eq!(parse_call_arguments("Register(a,,b)"), None);
        assert_eq!(parse_call_arguments("Register(make(a, b)"), None);
    }
}
