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

//! Grammar-driven call syntax, independent of type enrichment.

use crate::type_parser::parse_type_expression;
use class_diagram::{QualifiedTypeName, TypeArgument, TypeDescription, TypeNameSegment};
use pest::{iterators::Pair, Parser};
use pest_derive::Parser;
use sequence_logic::call_label::*;
use sequence_logic::MessageKind;
use std::sync::Arc;

#[derive(Parser)]
#[grammar = "../grammar/common.pest"]
#[grammar = "../grammar/class.pest"]
struct CallLabelParser;

/// Parses calls and preserves unparsed reply text.
pub fn label(kind: MessageKind, raw: &str) -> Result<Option<Arc<CallLabel>>, String> {
    if kind == MessageKind::Reply {
        Ok(Some(Arc::new(parse_reply_label(raw))))
    } else if raw.trim().is_empty() {
        Ok(Some(Arc::new(raw_label(raw))))
    } else {
        parse_call_label(raw).map(|label| Some(Arc::new(label)))
    }
}

/// Compatibility mode: unparsed reply text is retained without validation.
fn parse_reply_label(raw: &str) -> CallLabel {
    parse_call_label(raw).unwrap_or_else(|_| raw_label(raw))
}

fn raw_label(raw: &str) -> CallLabel {
    CallLabel {
        raw_label: raw.to_string(),
        qualifier: None,
        method_name: String::new(),
        template_arguments: ArgumentList::Listed { items: Vec::new() },
        arguments: ArgumentList::Listed { items: Vec::new() },
    }
}

pub fn parse_call_label(raw_label: &str) -> Result<CallLabel, String> {
    let text = raw_label.trim();
    let pair = [Rule::method, Rule::method_name]
        .into_iter()
        .find_map(|rule| {
            let pair = CallLabelParser::parse(rule, text).ok()?.next()?;
            (pair.as_span().start() == 0 && pair.as_span().end() == text.len()).then_some(pair)
        })
        .ok_or_else(|| "expected a complete call label".to_string())?;
    let mut label = CallLabel {
        raw_label: raw_label.to_string(),
        qualifier: None,
        method_name: String::new(),
        template_arguments: ArgumentList::Listed { items: Vec::new() },
        arguments: ArgumentList::Listed { items: Vec::new() },
    };
    if pair.as_rule() == Rule::method_name {
        parse_method_name(&mut label, pair, text);
    } else {
        for child in pair.into_inner() {
            match child.as_rule() {
                Rule::method_name => parse_method_name(&mut label, child, text),
                Rule::generic_param_list => {
                    label.template_arguments = ArgumentList::Listed {
                        items: child
                            .into_inner()
                            .filter(|item| item.as_rule() == Rule::template_param)
                            .map(|item| enriched_type(item.as_str().trim()))
                            .collect(),
                    };
                }
                Rule::param_list => {
                    label.arguments = ArgumentList::Listed {
                        items: child
                            .into_inner()
                            .filter(|item| {
                                matches!(
                                    item.as_rule(),
                                    Rule::param | Rule::typed_param_pack | Rule::c_variadic_param
                                )
                            })
                            .map(|item| enriched_type(item.as_str().trim()))
                            .collect(),
                    };
                }
                _ => {}
            }
        }
    }
    Ok(label)
}

fn parse_method_name(label: &mut CallLabel, pair: Pair<'_, Rule>, raw: &str) {
    let start = pair.as_span().start();
    let is_global = pair.as_str().trim_start().starts_with("::");
    let mut segments = Vec::new();
    let mut end = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::qualifier => {
                let segment = child.into_inner().next().unwrap();
                end = Some(segment.as_span().end());
                let mut children = segment.into_inner();
                let name = children.next().unwrap().as_str().to_string();
                let segment = match children.next() {
                    Some(angle) => TypeNameSegment::Template {
                        name,
                        arguments: angle
                            .into_inner()
                            .flat_map(|child| child.into_inner())
                            .filter(|child| child.as_rule() == Rule::type_arg)
                            .map(|child| TypeArgument::Value(child.as_str().trim().to_string()))
                            .collect(),
                    },
                    None => TypeNameSegment::Identifier(name),
                };
                segments.push(segment);
            }
            Rule::unqualified_method_name => {
                label.method_name = child.as_str().trim().to_string();
            }
            _ => unreachable!(),
        }
    }
    if let Some(end) = end {
        label.qualifier = Some(CallQualifier {
            raw_text: raw[start..end].trim().to_string(),
            name: QualifiedTypeName {
                segments,
                is_global,
            },
        });
    }
}

fn enriched_type(raw_text: &str) -> TypeDescription {
    TypeDescription {
        raw_text: raw_text.to_string(),
        expression: parse_type_expression(raw_text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use class_diagram::TypeExpr;

    #[test]
    fn accepts_numeric_and_qualified_names() {
        let parsed = parse("_123::Run()");
        assert_eq!(parsed.method_name, "Run");
        assert_eq!(parsed.qualifier.unwrap().raw_text, "_123");
        assert!(values(&parsed.arguments).is_empty());
        for (raw, method, qualifier) in [
            ("123()", "123", None),
            ("ns::123()", "123", Some("ns")),
            ("123::Run()", "Run", Some("123")),
            ("2Box<int>::3Run()", "3Run", Some("2Box<int>")),
        ] {
            let parsed = parse(raw);
            assert_eq!(parsed.method_name, method, "{raw}");
            assert_eq!(
                parsed.qualifier.as_ref().map(|q| q.raw_text.as_str()),
                qualifier,
                "{raw}"
            );
        }
    }

    fn parse(raw: &str) -> CallLabel {
        parse_call_label(raw).unwrap()
    }

    fn values(list: &ArgumentList) -> Vec<&str> {
        let ArgumentList::Listed { items, .. } = list;
        items.iter().map(|item| item.raw_text.as_str()).collect()
    }

    fn expressions(list: &ArgumentList) -> Vec<Option<&TypeExpr>> {
        let ArgumentList::Listed { items, .. } = list;
        items.iter().map(|item| item.expression.as_ref()).collect()
    }

    #[test]
    fn reply_preserves_text_and_parses_call_syntax_when_possible() {
        for raw in [" Data* ", "free text", "Foo(x,)", ""] {
            let parsed = label(MessageKind::Reply, raw).unwrap().unwrap();
            assert_eq!(parsed.raw_label, raw);
            assert!(parsed.method_name.is_empty());
            assert!(parsed.qualifier.is_none());
            assert!(values(&parsed.arguments).is_empty());
            assert!(values(&parsed.template_arguments).is_empty());
        }
        let parsed = label(MessageKind::Reply, "MakeResult(value)")
            .unwrap()
            .unwrap();
        assert_eq!(parsed.raw_label, "MakeResult(value)");
        assert_eq!(parsed.method_name, "MakeResult");
        assert_eq!(values(&parsed.arguments), ["value"]);
        for kind in [
            MessageKind::SynchCall,
            MessageKind::AsynchCall,
            MessageKind::Create,
            MessageKind::Delete,
        ] {
            assert!(label(kind, "Data*").is_err());
        }
    }

    #[test]
    fn unifies_absent_and_empty_lists() {
        let empty = ArgumentList::Listed { items: Vec::new() };
        for raw in [" Foo ", "Foo( )", "operator()"] {
            let parsed = parse(raw);
            assert_eq!(parsed.arguments, empty, "{raw}");
            assert_eq!(parsed.template_arguments, empty, "{raw}");
            assert_eq!(parsed.raw_label, raw);
        }
    }

    #[test]
    fn preserves_qualified_template_call_and_argument_text() {
        let raw = "  ns::Box<void(int)>::Run<T>( value, int )  ";
        let label = parse(raw);
        assert_eq!(label.raw_label, raw);
        assert_eq!(label.method_name, "Run");
        assert_eq!(
            label.qualifier.as_ref().unwrap().raw_text,
            "ns::Box<void(int)>"
        );
        assert_eq!(values(&label.template_arguments), ["T"]);
        assert_eq!(values(&label.arguments), ["value", "int"]);
        let raw = " \tRun( const T & )\n";
        let label = parse(raw);
        assert_eq!(label.raw_label, raw);
        assert_eq!(values(&label.arguments), ["const T &"]);
        assert_eq!(
            values(&parse("Foo<T>()<U, V>").template_arguments),
            ["U", "V"]
        );
        assert!(parse_call_label("Foo(make(x))").is_ok());
    }

    #[test]
    fn preserves_non_global_segments_and_bare_global_method() {
        let label = parse("  first<T>::second::Run()  ");
        let qualifier = label.qualifier.unwrap();
        assert_eq!(qualifier.raw_text, "first<T>::second");
        assert_eq!(
            qualifier.name,
            QualifiedTypeName {
                is_global: false,
                segments: vec![
                    TypeNameSegment::Template {
                        name: "first".into(),
                        arguments: vec![TypeArgument::Value("T".into())],
                    },
                    "second".into(),
                ],
            }
        );
        assert_eq!(qualifier.unqualified_name(), "second");

        let label = parse("::Run()");
        assert_eq!(label.method_name, "Run");
        assert_eq!(label.qualifier, None);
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
                "operator new(x)",
                "operator new",
                None,
                None,
                Some(vec!["x"]),
            ),
            (
                "operator newThing()",
                "operator newThing",
                None,
                None,
                Some(vec![]),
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
            assert_eq!(label.method_name, name, "{raw}");
            assert_eq!(
                label.qualifier.as_ref().map(|q| q.raw_text.as_str()),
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
    fn grammar_rejects_malformed_calls() {
        for raw in [
            "Box<A,,B>::Foo<C,,D>(x,,y) junk",
            "Box<A,,B>::Foo(x)",
            "Foo(a,,b)",
            "Foo(,a)",
            "Foo(a,)",
            "Foo(a,  )",
            "Foo<,T>()",
            "Foo<T,>()",
            "Foo<T,  >()",
            "Foo(Map<A,[B}>,c)",
            "Foo(a<b,\"c>d)",
            "Foo(a",
            "Foo(x) junk",
            "operator",
            "operator <(x)",
            "Foo<T(x)",
            "::ns::Box< Map<A, B> >::Run(x) trailing",
            "::ns::Box<T,>::Run(x)",
            "Service<T,>::Register(cb)",
            "ns::Service<T,>::Register(cb)",
            "Register<T,>(cb)",
            "Foo(a + b)",
            "Foo<>(),",
            "operator Box<T]>()",
            "operator Box<\"T>()",
        ] {
            assert!(parse_call_label(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn parses_argument_type_expressions_and_preserves_raw_text() {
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
        assert_eq!(label.raw_label, raw);
        assert_eq!(label.method_name, "Foo");
        assert_eq!(values(&label.arguments), ["std::vector<int>", "cb"]);
        assert_eq!(
            expressions(&label.arguments),
            [
                Some(&expected),
                Some(&TypeExpr::NamedType(QualifiedTypeName {
                    segments: vec!["cb".into()],
                    is_global: false,
                })),
            ]
        );
        assert_eq!(
            label.qualifier.as_ref().unwrap().name,
            QualifiedTypeName {
                segments: vec![
                    "std".into(),
                    TypeNameSegment::Template {
                        name: "vector".into(),
                        arguments: vec![TypeArgument::Value("int".into())],
                    },
                ],
                is_global: false,
            }
        );
        let label = parse("Foo<int>(const T &)");
        assert_eq!(label.method_name, "Foo");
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
        let label = parse("Foo(int, ...)");
        assert_eq!(values(&label.arguments), ["int", "..."]);
        assert_eq!(expressions(&label.arguments)[1], None);
    }
}
