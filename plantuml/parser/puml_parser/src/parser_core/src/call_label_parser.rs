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

//! Grammar-driven call syntax and recovery, independent of type enrichment.

use crate::type_parser::parse_type_expression;
use class_diagram::{TypeDescription, TypeExpr};
use pest::{iterators::Pair, Parser};
use pest_derive::Parser;
use sequence_logic::call_label::*;
use sequence_logic::MessageKind;
use std::sync::Arc;

#[derive(Parser)]
#[grammar = "../grammar/common.pest"]
struct CallLabelParser;

/// Parses every message kind; consumers apply call policies only to call kinds.
pub fn label(_kind: MessageKind, raw: &str) -> Option<Arc<CallLabel>> {
    Some(Arc::new(parse_call_label(raw)))
}

pub fn parse_call_label(raw_label: &str) -> CallLabel {
    let mut label = CallLabel {
        raw_label: raw_label.to_string(),
        qualifier: None,
        name: String::new(),
        template_arguments: ArgumentList::Listed { items: Vec::new() },
        arguments: ArgumentList::Listed { items: Vec::new() },
        error: None,
    };
    let Ok(mut pairs) = CallLabelParser::parse(Rule::call_label, raw_label) else {
        label.error = Some(problem(CallParseErrorKind::InvalidCallSyntax));
        return label;
    };
    for pair in pairs.next().unwrap().into_inner() {
        match pair.as_rule() {
            Rule::call_method => {
                let mut has_call_list = false;
                for child in pair.into_inner() {
                    match child.as_rule() {
                        Rule::method_name => {
                            parse_method_name(&mut label, child, raw_label);
                        }
                        Rule::explicit_angle => label.template_arguments = argument_list(child),
                        Rule::call_list => {
                            has_call_list = true;
                            label.arguments = argument_list(child);
                        }
                        Rule::const_method_qualifier
                        | Rule::noexcept_method_qualifier
                        | Rule::trailing_override_qualifier
                        | Rule::final_method_qualifier => {}
                        _ => unreachable!(),
                    }
                }
                if matches!(label.template_arguments, ArgumentList::Malformed(_)) && !has_call_list
                {
                    label.arguments =
                        ArgumentList::Malformed(problem(CallParseErrorKind::InvalidCallSyntax));
                }
            }
            Rule::trailing => {
                label
                    .error
                    .get_or_insert(problem(CallParseErrorKind::TrailingText));
            }
            Rule::EOI => {}
            _ => unreachable!(),
        }
    }
    label
}

fn parse_method_name(label: &mut CallLabel, pair: Pair<'_, Rule>, raw: &str) {
    let start = pair.as_span().start();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::qualifier => {
                let segment = child.into_inner().next().unwrap();
                for inner in segment.clone().into_inner() {
                    if inner.as_rule() == Rule::explicit_angle {
                        if let ArgumentList::Malformed(error) = argument_list(inner) {
                            label.error.get_or_insert(error);
                        }
                    }
                }
                label.qualifier = Some(CallQualifier {
                    name: enriched_type(raw[start..segment.as_span().end()].trim()),
                });
            }
            Rule::unqualified_method_name => {
                label.name = child.as_str().trim().to_string();
                if label.name == "operator" {
                    label.error = Some(problem(CallParseErrorKind::InvalidCallSyntax));
                }
            }
            _ => unreachable!(),
        }
    }
}

fn problem(kind: CallParseErrorKind) -> CallParseError {
    CallParseError { kind }
}

// Pair order preserves the first structural error, including nested recovery nodes.
fn syntax_problem(pair: Pair<'_, Rule>) -> Option<CallParseError> {
    let kind = match pair.as_rule() {
        Rule::mismatch => Some(CallParseErrorKind::MismatchedDelimiter),
        Rule::unclosed => Some(CallParseErrorKind::UnclosedDelimiter),
        Rule::unclosed_quote => Some(CallParseErrorKind::UnclosedQuote),
        _ => None,
    };
    kind.map(problem)
        .or_else(|| pair.into_inner().find_map(syntax_problem))
}

fn argument_list(pair: Pair<'_, Rule>) -> ArgumentList {
    let mut items = Vec::new();
    let mut first_error = None;
    let children: Vec<_> = pair.into_inner().collect();
    let closed = children
        .last()
        .is_none_or(|child| !matches!(child.as_rule(), Rule::mismatch | Rule::unclosed));
    let slots = children
        .iter()
        .filter(|child| matches!(child.as_rule(), Rule::slot | Rule::angle_slot))
        .count();
    let count = children.len();
    for (index, child) in children.into_iter().enumerate() {
        if matches!(child.as_rule(), Rule::slot | Rule::angle_slot) {
            let text = child.as_str().trim();
            if text.is_empty() && slots > 1 && (closed || index + 2 < count) {
                first_error.get_or_insert(problem(CallParseErrorKind::MissingArgument));
            }
            if let Some(error) = syntax_problem(child) {
                first_error.get_or_insert(error);
            }
            if !text.is_empty() {
                items.push(if text == "..." {
                    Argument::Placeholder {}
                } else {
                    Argument::Value {
                        value: enriched_type(text),
                    }
                });
            }
        } else if let Some(error) = syntax_problem(child) {
            first_error.get_or_insert(error);
        }
    }
    first_error.map_or(ArgumentList::Listed { items }, ArgumentList::Malformed)
}

fn enriched_type(raw_text: &str) -> TypeDescription {
    TypeDescription {
        raw_text: raw_text.to_string(),
        expression: parse_type_expression(raw_text).filter(type_only_shape),
    }
}

// Bare names, calls and named subscripts are ambiguous values; templates remain syntax-only.
fn type_only_shape(expression: &TypeExpr) -> bool {
    match expression {
        TypeExpr::Builtin(_) | TypeExpr::Template { .. } => true,
        TypeExpr::Const(inner)
        | TypeExpr::Volatile(inner)
        | TypeExpr::Pointer(inner)
        | TypeExpr::Reference(inner)
        | TypeExpr::RValueReference(inner) => {
            matches!(inner.as_ref(), TypeExpr::NamedType(_)) || type_only_shape(inner)
        }
        TypeExpr::Array { element, .. } => type_only_shape(element),
        TypeExpr::NamedType(_) | TypeExpr::Function { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_names_and_preserves_invalid_input() {
        let parsed = parse("_123::Run()");
        assert!(!parsed.has_errors(), "{parsed:?}");
        assert_eq!(parsed.name, "Run");
        assert_eq!(parsed.qualifier.unwrap().name.raw_text, "_123");
        assert!(values(&parsed.arguments).is_empty());
        for raw in ["123()", "ns::123()"] {
            let parsed = parse(raw);
            assert_eq!(parsed.raw_label, raw);
            assert!(parsed.has_errors(), "{parsed:?}");
            assert_eq!(
                parsed.error,
                Some(problem(CallParseErrorKind::InvalidCallSyntax)),
                "{raw}"
            );
        }
    }

    #[test]
    fn preserves_argument_whitespace_and_reports_trailing_text() {
        let raw = " \tRun( a \t b\nc, // text )\n";
        let parsed = parse(raw);
        assert!(!parsed.has_errors(), "{parsed:?}");
        assert_eq!(parsed.raw_label, raw);
        assert_eq!(values(&parsed.arguments), ["a \t b\nc", "// text"]);
        let raw = "Run(x) // text";
        let parsed = parse(raw);
        assert_eq!(parsed.raw_label, raw);
        assert_eq!(parsed.name, "Run");
        assert_eq!(values(&parsed.arguments), ["x"]);
        assert_eq!(
            parsed.error,
            Some(problem(CallParseErrorKind::TrailingText))
        );
        assert!(parsed.has_errors());
    }

    fn parse(raw: &str) -> CallLabel {
        parse_call_label(raw)
    }

    fn values(list: &ArgumentList) -> Vec<&str> {
        let ArgumentList::Listed { items, .. } = list else {
            panic!("{list:?}")
        };
        items
            .iter()
            .map(|item| match item {
                Argument::Value { value, .. } => value.raw_text.as_str(),
                Argument::Placeholder { .. } => "...",
            })
            .collect()
    }

    fn expressions(list: &ArgumentList) -> Vec<Option<&TypeExpr>> {
        let ArgumentList::Listed { items, .. } = list else {
            panic!("{list:?}")
        };
        items
            .iter()
            .map(|item| match item {
                Argument::Value { value, .. } => value.expression.as_ref(),
                Argument::Placeholder { .. } => None,
            })
            .collect()
    }

    #[test]
    fn unifies_absent_and_empty_lists_and_preserves_placeholders() {
        let empty = ArgumentList::Listed { items: Vec::new() };
        for raw in [" Foo ", "Foo( )", "Foo<>", "Foo<>( )", "operator()"] {
            let parsed = parse(raw);
            assert_eq!(parsed.arguments, empty, "{raw}");
            assert_eq!(parsed.template_arguments, empty, "{raw}");
            assert!(!parsed.has_errors(), "{parsed:?}");
            assert_eq!(parsed.raw_label, raw);
        }
        let placeholder = parse("Foo(a, ..., a...b)");
        let ArgumentList::Listed { items, .. } = &placeholder.arguments else {
            panic!()
        };
        assert!(matches!(items[1], Argument::Placeholder { .. }));
        assert_eq!(values(&placeholder.arguments), ["a", "...", "a...b"]);
        assert!(!placeholder.has_errors());
    }

    #[test]
    fn preserves_qualified_template_call_and_argument_text() {
        let raw = "  ns::Box<void(int)>::Run<Map<A, B>, ...>( value, std::move(cb) )  ";
        let label = parse(raw);
        assert!(!label.has_errors(), "{label:?}");
        assert_eq!(label.raw_label, raw);
        assert_eq!(label.name, "Run");
        assert_eq!(
            label.qualifier.as_ref().unwrap().name.raw_text,
            "ns::Box<void(int)>"
        );
        assert_eq!(values(&label.template_arguments), ["Map<A, B>", "..."]);
        assert_eq!(values(&label.arguments), ["value", "std::move(cb)"]);
    }

    #[test]
    fn recognizes_operators_and_global_qualification() {
        for (raw, name, qualifier, templates, args) in [
            (
                "operator<(x)",
                "operator<",
                None,
                None::<Vec<&str>>,
                Some(vec!["x"]),
            ),
            (
                "ns::Box<T>::operator std::function<void(Map<int, float>)>()",
                "operator std::function<void(Map<int, float>)>",
                Some("ns::Box<T>"),
                None,
                Some(vec![]),
            ),
            (
                "::outer::inner::Run()",
                "Run",
                Some("::outer::inner"),
                None,
                Some(vec![]),
            ),
        ] {
            let label = parse(raw);
            assert_eq!(label.name, name, "{raw}");
            assert!(!label.has_errors(), "{label:?}");
            assert_eq!(
                label.qualifier.as_ref().map(|q| q.name.raw_text.as_str()),
                qualifier,
                "{raw}"
            );
            for (list, expected) in [
                (&label.template_arguments, templates),
                (&label.arguments, args),
            ] {
                if let Some(expected) = expected {
                    assert_eq!(values(list), expected, "{raw}");
                } else {
                    assert_eq!(list, &ArgumentList::Listed { items: Vec::new() }, "{raw}");
                }
            }
        }
    }

    #[test]
    fn grammar_recovery_preserves_first_error_and_independent_lists() {
        let parsed = parse("Box<A,,B>::Foo<C,,D>(x,,y) junk");
        assert!(parsed.has_errors());
        assert_eq!(parsed.name, "Foo");
        assert_eq!(
            parsed.error,
            Some(problem(CallParseErrorKind::MissingArgument))
        );
        assert_eq!(
            parsed.template_arguments,
            ArgumentList::Malformed(problem(CallParseErrorKind::MissingArgument))
        );
        assert_eq!(
            parsed.arguments,
            ArgumentList::Malformed(problem(CallParseErrorKind::MissingArgument))
        );
        let label = parse("Box<A,,B>::Foo(x)");
        assert_eq!(label.name, "Foo");
        assert_eq!(label.qualifier.as_ref().unwrap().name.raw_text, "Box<A,,B>");
        assert_eq!(values(&label.arguments), ["x"]);
        assert_eq!(
            label.error.unwrap().kind,
            CallParseErrorKind::MissingArgument
        );
        assert!(label.has_errors());
    }

    #[test]
    fn exposes_list_errors_without_duplicating_label_error() {
        for (raw, kind) in [
            ("Foo(a,,b)", CallParseErrorKind::MissingArgument),
            ("Foo(Map<A,[B}>,c)", CallParseErrorKind::MismatchedDelimiter),
            ("Foo(a<b,\"c>d)", CallParseErrorKind::UnclosedQuote),
        ] {
            let label = parse(raw);
            let ArgumentList::Malformed(problem) = label.arguments else {
                panic!("{label:?}")
            };
            assert_eq!(problem.kind, kind);
            assert!(label.error.is_none(), "{label:?}");
            assert!(label.has_errors());
            assert_eq!(label.name, "Foo");
        }
    }

    #[test]
    fn balances_candidate_templates_without_swallowing_comparisons() {
        for (raw, expected) in [
            (
                "Foo(Map<A,Map<B,C>>, make<Map<A,B>>(x))",
                vec!["Map<A,Map<B,C>>", "make<Map<A,B>>(x)"],
            ),
            (
                "Foo(a<b, Map<A,B>, c>d, make<T>(x), e<=f, g<<h, i>>j, k>=l)",
                vec![
                    "a<b",
                    "Map<A,B>",
                    "c>d",
                    "make<T>(x)",
                    "e<=f",
                    "g<<h",
                    "i>>j",
                    "k>=l",
                ],
            ),
            (
                r#"Foo(Map<"a\",>b", '>', B>, c)"#,
                vec![r#"Map<"a\",>b", '>', B>"#, "c"],
            ),
        ] {
            let label = parse(raw);
            assert!(!label.has_errors(), "{label:?}");
            assert_eq!(values(&label.arguments), expected, "{raw}");
        }
    }

    #[test]
    fn conversion_targets_use_strict_type_grammar_and_preserve_spelling() {
        for target in [
            "bool",
            "unsigned long long",
            "const ::ns::Map<int, std::vector<const T*>>::value_type* volatile&",
            "volatile ns::Value<T> const* const* volatile&&",
            "typename T::template rebind<int>::type*",
            "std::function<void(Map<int, float>)>",
        ] {
            let raw = format!("  ns::Owner<T>::operator {target}() const  ");
            let label = parse(&raw);
            assert!(!label.has_errors(), "{label:?}");
            assert_eq!(label.raw_label, raw);
            assert_eq!(label.name, format!("operator {target}"));
            assert_eq!(label.qualifier.unwrap().name.raw_text, "ns::Owner<T>");
            assert!(values(&label.arguments).is_empty());
            assert!(values(&label.template_arguments).is_empty());
        }
        for target in [
            "T&*",
            "T&&&",
            "T&&*",
            "T& &",
            "Box<T]>",
            "Box<\"T>",
            "Box<T",
            "Box<A,,B>",
            "T + U",
            "T[3]",
            "{T}",
        ] {
            let raw = format!("operator {target}()");
            let label = parse(&raw);
            assert_eq!(label.raw_label, raw);
            assert!(label.has_errors(), "{label:?}");
            assert_eq!(
                label.error,
                Some(problem(CallParseErrorKind::InvalidCallSyntax)),
                "{raw}"
            );
        }
    }

    #[test]
    fn rejects_malformed_explicit_templates_and_conversion_types() {
        let label = parse("Foo<T(x)");
        assert!(matches!(
            label.template_arguments,
            ArgumentList::Malformed(_)
        ));
        assert!(matches!(label.arguments, ArgumentList::Malformed(_)));
        assert!(label.error.is_none());
        assert!(label.has_errors());
        for raw in ["operator Box<T]>()", "operator Box<\"T>()"] {
            let label = parse(raw);
            assert!(label.has_errors(), "{label:?}");
            assert_eq!(
                label.error.unwrap().kind,
                CallParseErrorKind::InvalidCallSyntax,
                "{raw}"
            );
        }
    }

    #[test]
    fn enriches_type_shapes_and_keeps_ambiguous_values_raw() {
        let raw = "std::vector<int>::Foo(std::vector<int>, cb)";
        let label = parse(raw);
        let expected = TypeExpr::Template {
            name: class_diagram::QualifiedTypeName {
                segments: vec!["std".into(), "vector".into()],
                is_global: false,
            },
            arguments: vec![class_diagram::TypeArgument::Type(TypeExpr::Builtin(
                "int".into(),
            ))],
        };
        assert!(!label.has_errors());
        assert_eq!(label.raw_label, raw);
        assert_eq!(label.name, "Foo");
        assert_eq!(values(&label.arguments), ["std::vector<int>", "cb"]);
        assert_eq!(expressions(&label.arguments), [Some(&expected), None]);
        assert_eq!(
            label.qualifier.as_ref().unwrap().name.expression,
            Some(expected)
        );
        let label = parse("Foo<int>(const T &)");
        assert!(!label.has_errors());
        assert_eq!(label.name, "Foo");
        assert_eq!(values(&label.template_arguments), ["int"]);
        assert_eq!(values(&label.arguments), ["const T &"]);
        assert_eq!(
            expressions(&label.template_arguments),
            [Some(&TypeExpr::Builtin("int".into()))]
        );
        assert!(matches!(
            expressions(&label.arguments).as_slice(),
            [Some(TypeExpr::Reference(inner))]
                if matches!(inner.as_ref(), TypeExpr::Const(named)
                    if matches!(named.as_ref(), TypeExpr::NamedType(_)))
        ));
    }
}
