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

//! Argument projection and matching for sequence refinement links.

use super::super::{type_names, Argument, ArgumentList, CallLabel};

fn refinement_arguments(label: &CallLabel) -> Option<Vec<String>> {
    if label.has_errors() {
        return None;
    }
    let ArgumentList::Listed { items, .. } = &label.arguments else {
        return None;
    };
    (!items.is_empty()).then(|| {
        items
            .iter()
            .map(|item| match item {
                Argument::Value { value, .. } => normalize_argument(&value.raw_text),
                Argument::Placeholder { .. } => "...".to_string(),
            })
            .collect()
    })
}

fn normalize_argument(argument: &str) -> String {
    let argument = argument.trim();
    if type_names::contains_literal(argument) {
        return argument.to_string();
    }
    type_names::normalize_type_spelling(&argument.split_whitespace().collect::<Vec<_>>().join(" "))
        .replace(" <", "<")
        .replace("< ", "<")
        .replace(" >", ">")
        .replace(" ::", "::")
        .replace(":: ", "::")
        .replace(", ", ",")
}

/// Both argument lists are written and differ in count or in an argument.
pub(super) fn arguments_conflict(a: &CallLabel, b: &CallLabel) -> bool {
    let a = refinement_arguments(a);
    let b = refinement_arguments(b);
    normalized_arguments_conflict(a.as_deref(), b.as_deref())
}

fn normalized_arguments_conflict(a: Option<&[String]>, b: Option<&[String]>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    a.len() != b.len() || a.iter().zip(b).any(|(a, b)| !same_argument(a, b))
}

/// A scope or type prefix is optional; a bare `*` or `&` is an operator, not a type.
fn same_argument(a: &str, b: &str) -> bool {
    let qualified = |long: &str, short: &str| {
        long.strip_suffix(short).is_some_and(|prefix| {
            prefix.ends_with([' ', '&', '*', ':'])
                && prefix.chars().any(char::is_alphanumeric)
                && valid_argument_prefix(prefix)
        })
    };
    a == b || qualified(a, b) || qualified(b, a)
}

fn valid_argument_prefix(prefix: &str) -> bool {
    let mut depth = 0;
    let mut previous = None;
    for c in prefix.chars().filter(|&c| c != ' ') {
        match c {
            '<' if previous.is_some_and(|c: char| c.is_alphanumeric() || c == '_') => {
                depth += 1;
            }
            '>' if depth > 0 && previous != Some(',') => depth -= 1,
            ',' if depth > 0
                && previous.is_some_and(|c: char| {
                    c.is_alphanumeric() || matches!(c, '_' | '>' | '&' | '*')
                }) => {}
            c if c.is_alphanumeric() || matches!(c, '_' | ':' | '&' | '*') => {}
            _ => return false,
        }
        previous = Some(c);
    }
    depth == 0
}

#[cfg(test)]
mod tests {
    use super::normalized_arguments_conflict as arguments_conflict;
    use super::*;
    use parser_core::call_label_parser::parse_call_label;

    fn arguments(label: &str) -> Option<Vec<String>> {
        refinement_arguments(&parse_call_label(label))
    }

    #[test]
    fn refinement_projection_ignores_the_qualifier() {
        assert_eq!(
            arguments("Proxy<Interface>::Create(HandleType, Map<A, B>)"),
            Some(vec!["HandleType".to_string(), "Map<A,B>".to_string()])
        );
    }

    #[test]
    fn refinement_projection_splits_top_level_commas() {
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
    fn refinement_projection_is_none_without_arguments() {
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
        let qualified = arguments("Send(mystd::value)");
        let unqualified = arguments("Send(myvalue)");
        assert!(arguments_conflict(
            qualified.as_deref(),
            unqualified.as_deref()
        ));
        assert!(arguments_conflict(
            unqualified.as_deref(),
            qualified.as_deref()
        ));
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
    fn scope_and_balanced_template_prefixes_equal_the_bare_name() {
        for (qualified, bare) in [
            ("Mode::d", "d"),
            ("int d", "d"),
            ("const Mode& mode", "mode"),
            ("Map<A,B> d", "d"),
            ("Map<A,Vector<B>> d", "d"),
            ("const ns::Map<A,ns::Vector<B>>& d", "d"),
            ("Map<> d", "d"),
        ] {
            let declared = normalize_argument(qualified);
            assert!(same_argument(&declared, bare), "{qualified}");
            assert!(same_argument(bare, &declared), "{qualified}");
        }
    }

    #[test]
    fn malformed_angle_and_top_level_comma_prefixes_are_not_types() {
        for argument in [
            "c > d",
            "c < d",
            "c >> d",
            "c << d",
            "Map<A d",
            "Map<A>> d",
            "Map<<A>> d",
            "Map<,A> d",
            "Map<A,> d",
            "Map<A,,B> d",
            "A,B d",
        ] {
            assert!(!same_argument(argument, "d"), "{argument}");
            assert!(!same_argument("d", argument), "{argument}");
        }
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
    fn refinement_projection_normalizes_types_and_keeps_literals() {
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
    fn refinement_projection_splits_top_level_commas_only() {
        assert_eq!(
            arguments("Register(first, make_pair(a, b), Type<x, y>{})"),
            Some(vec![
                "first".to_string(),
                "make_pair(a,b)".to_string(),
                "Type<x,y>{}".to_string()
            ])
        );
    }

    #[test]
    fn refinement_projection_preserves_empty_list_and_placeholder_policy() {
        assert_eq!(
            arguments("Register(a,\\n b)"),
            Some(vec!["a".to_string(), "\\n b".to_string()])
        );
        assert_eq!(arguments("Register(...)"), Some(vec!["...".to_string()]));
        assert_eq!(arguments("Register()"), None);
        assert_eq!(arguments("Register"), None);
    }

    #[test]
    fn refinement_projection_keeps_comparisons_separate() {
        assert_eq!(
            arguments("Register(a < b, c > d)"),
            Some(vec!["a<b".to_string(), "c> d".to_string()])
        );
    }

    #[test]
    fn refinement_projection_rejects_malformed_lists() {
        assert_eq!(arguments("Register(a,,b)"), None);
        assert_eq!(arguments("Register(make(a, b)"), None);
    }

    #[test]
    fn refinement_projection_regression_matrix() {
        let cases = [
            ("Foo", None),
            ("Foo()", None),
            ("Foo(...)", Some(vec!["..."])),
            ("Foo(a, ..., b)", Some(vec!["a", "...", "b"])),
            ("Foo(Map<A, B>)", Some(vec!["Map<A,B>"])),
            ("Foo(a < b, c > d)", Some(vec!["a<b", "c> d"])),
            ("Foo(a,,b)", None),
            ("Foo(a", None),
            ("Foo(a) junk", None),
            ("operator()(x)", Some(vec!["x"])),
            ("ns::Box<void(int)>::Foo(x)", Some(vec!["x"])),
            ("Foo<T>(x)", Some(vec!["x"])),
            ("Foo([a})", None),
        ];
        for (label, extracted) in cases {
            let owned = |items: Option<Vec<&str>>| {
                items.map(|items| items.into_iter().map(str::to_string).collect::<Vec<_>>())
            };
            assert_eq!(arguments(label), owned(extracted), "{label}");
        }
    }

    #[test]
    fn refinement_projection_preserves_escaped_quotes() {
        let label = r#"Foo("a\", b", c)"#;
        assert_eq!(
            arguments(label),
            Some(vec![r#""a\", b""#.to_string(), "c".to_string()])
        );
    }

    #[test]
    fn refinement_projection_preserves_newlines_inside_literals() {
        for literal in [r#""a\nb""#, "\"a\nb\"", "\"a\rb\""] {
            let label = format!("Foo({literal}, c)");
            assert_eq!(
                arguments(&label),
                Some(vec![literal.to_string(), "c".to_string()])
            );
        }
    }
}
