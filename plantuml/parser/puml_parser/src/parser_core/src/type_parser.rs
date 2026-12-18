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

use crate::common_parser::{PlantUmlCommonParser, Rule};
use class_diagram::{QualifiedTypeName, TypeArgument, TypeDescription, TypeExpr, TypeNameSegment};
use log::warn;
use pest::Parser;

/// Parses a complete syntactic type spelling without resolving declarations.
pub fn parse_type_expression(input: &str) -> Option<TypeExpr> {
    let input = input.trim();
    let pair = PlantUmlCommonParser::parse(Rule::type_name, input)
        .ok()?
        .next()?;
    if pair.as_span().start() != 0 || pair.as_span().end() != input.len() {
        return None;
    }
    parse_type(pair).expression
}

pub fn parse_type(pair: pest::iterators::Pair<Rule>) -> TypeDescription {
    TypeDescription {
        raw_text: pair.as_str().trim().to_string(),
        expression: parse_type_expr(pair),
    }
}

fn parse_type_expr(pair: pest::iterators::Pair<Rule>) -> Option<TypeExpr> {
    match pair.as_rule() {
        Rule::type_name => parse_type_expr(pair.into_inner().next()?),
        Rule::type_expr => {
            let raw_text = pair.as_str();
            let mut expression = None;
            let mut leading_const = false;
            let mut leading_volatile = false;
            for child in pair.into_inner() {
                match child.as_rule() {
                    Rule::typename_keyword => {}
                    Rule::const_qualifier => {
                        if leading_const {
                            warn!("Duplicate const qualifier in type expression {raw_text:?}; preserving raw text only");
                            return None;
                        }
                        leading_const = true;
                    }
                    Rule::volatile_qualifier => {
                        if leading_volatile {
                            warn!("Duplicate volatile qualifier in type expression {raw_text:?}; preserving raw text only");
                            return None;
                        }
                        leading_volatile = true;
                    }
                    Rule::builtin_type => {
                        expression = Some(TypeExpr::Builtin(
                            child
                                .as_str()
                                .split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" "),
                        ));
                    }
                    Rule::type_qualified_name => {
                        if child.as_str() == "decltype" {
                            return None;
                        }
                        expression = Some(TypeExpr::NamedType(parse_named_type(child)?));
                    }
                    Rule::generic_type_args => {
                        let TypeExpr::NamedType(name) = expression.take()? else {
                            return None;
                        };
                        let arguments = parse_type_arguments(child)?;
                        expression = Some(TypeExpr::Template { name, arguments });
                    }
                    Rule::member_type_suffix => {
                        let mut owner = type_name_segments(expression.take()?)?;
                        let mut children = child
                            .into_inner()
                            .filter(|child| child.as_rule() != Rule::template_keyword);
                        let mut member = parse_named_type(children.next()?)?;
                        if let Some(arguments) = children.next() {
                            template_name_segment(&mut member, parse_type_arguments(arguments)?)?;
                        }
                        owner.segments.extend(member.segments);
                        expression = Some(TypeExpr::NamedType(owner));
                    }
                    Rule::type_suffix
                    | Rule::function_type_suffix
                    | Rule::function_pointer_suffix => {
                        let mut inner = expression.take()?;
                        if leading_const {
                            inner = TypeExpr::Const(Box::new(inner));
                        }
                        if leading_volatile {
                            inner = TypeExpr::Volatile(Box::new(inner));
                        }
                        leading_const = false;
                        leading_volatile = false;
                        expression = Some(match child.as_rule() {
                            Rule::function_type_suffix => parse_function_type(inner, child, false)?,
                            Rule::function_pointer_suffix => {
                                parse_function_pointer(inner, child, raw_text)?
                            }
                            _ => parse_type_suffix(inner, child, raw_text)?,
                        });
                    }
                    Rule::function_type_noexcept => {
                        let TypeExpr::Function { is_noexcept, .. } = expression.as_mut()? else {
                            return None;
                        };
                        *is_noexcept = true;
                    }
                    _ => return None,
                }
            }
            let mut expression = expression?;
            if leading_const {
                expression = TypeExpr::Const(Box::new(expression));
            }
            if leading_volatile {
                expression = TypeExpr::Volatile(Box::new(expression));
            }
            Some(expression)
        }
        _ => None,
    }
}

fn template_name_segment(name: &mut QualifiedTypeName, arguments: Vec<TypeArgument>) -> Option<()> {
    let TypeNameSegment::Identifier(identifier) = name.segments.pop()? else {
        return None;
    };
    name.segments.push(TypeNameSegment::Template {
        name: identifier,
        arguments,
    });
    Some(())
}

fn type_name_segments(expression: TypeExpr) -> Option<QualifiedTypeName> {
    match expression {
        TypeExpr::NamedType(name) => Some(name),
        TypeExpr::Template {
            mut name,
            arguments,
        } => {
            template_name_segment(&mut name, arguments)?;
            Some(name)
        }
        _ => None,
    }
}

fn parse_named_type(pair: pest::iterators::Pair<Rule>) -> Option<QualifiedTypeName> {
    let normalized = pair.as_str().replace("::", ".");
    let name = normalized.strip_prefix('.').unwrap_or(&normalized);
    if name.split('.').any(|segment| {
        segment
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit())
    }) {
        return None;
    }
    Some(QualifiedTypeName {
        segments: name.split('.').map(Into::into).collect(),
        is_global: normalized.starts_with('.'),
    })
}

fn parse_function_type(
    return_type: TypeExpr,
    parameters: pest::iterators::Pair<Rule>,
    is_noexcept: bool,
) -> Option<TypeExpr> {
    let mut parameter_types = Vec::new();
    let mut is_variadic = false;
    for child in parameters.into_inner() {
        match child.as_rule() {
            Rule::type_expr_list => {
                parameter_types = child
                    .into_inner()
                    .map(parse_type_expr)
                    .collect::<Option<_>>()?
            }
            Rule::varargs => is_variadic = true,
            _ => return None,
        }
    }
    if matches!(parameter_types.as_slice(), [TypeExpr::Builtin(name)] if name == "void") {
        parameter_types.clear();
    }
    Some(TypeExpr::Function {
        return_type: Box::new(return_type),
        parameter_types,
        is_variadic,
        is_noexcept,
    })
}

fn parse_function_pointer(
    return_type: TypeExpr,
    suffix: pest::iterators::Pair<Rule>,
    raw_text: &str,
) -> Option<TypeExpr> {
    let mut children = suffix.into_inner();
    let declarator = children.next()?;
    let parameters = children.next()?;
    let expression = parse_function_type(return_type, parameters, children.next().is_some())?;
    parse_type_suffix(expression, declarator, raw_text)
}

fn parse_type_arguments(pair: pest::iterators::Pair<Rule>) -> Option<Vec<TypeArgument>> {
    pair.into_inner()
        .map(|argument| {
            let value = argument.into_inner().next()?;
            if value
                .as_str()
                .bytes()
                .all(|character| character.is_ascii_digit())
            {
                return Some(TypeArgument::Value(value.as_str().to_string()));
            }
            match value.as_rule() {
                Rule::template_value => {
                    Some(TypeArgument::Value(value.as_str().trim().to_string()))
                }
                Rule::type_expr => parse_type_expr(value).map(TypeArgument::Type),
                _ => None,
            }
        })
        .collect()
}

fn append_array_dimension(expression: TypeExpr, size: Option<String>) -> TypeExpr {
    match expression {
        TypeExpr::Array {
            element,
            size: outer_size,
        } => TypeExpr::Array {
            element: Box::new(append_array_dimension(*element, size)),
            size: outer_size,
        },
        element => TypeExpr::Array {
            element: Box::new(element),
            size,
        },
    }
}

fn parse_type_suffix(
    mut expression: TypeExpr,
    suffix: pest::iterators::Pair<Rule>,
    raw_text: &str,
) -> Option<TypeExpr> {
    let mut pointer_const = false;
    let mut pointer_volatile = false;
    for child in suffix.into_inner() {
        expression = match child.as_rule() {
            Rule::array_suffix => {
                let size = child
                    .into_inner()
                    .next()
                    .map(|size| size.as_str().to_string());
                append_array_dimension(expression, size)
            }
            Rule::pointer_suffix => TypeExpr::Pointer(Box::new(expression)),
            Rule::reference_suffix if child.as_str() == "&&" => {
                TypeExpr::RValueReference(Box::new(expression))
            }
            Rule::reference_suffix => TypeExpr::Reference(Box::new(expression)),
            Rule::const_qualifier => {
                if pointer_const {
                    warn!("Duplicate const qualifier on pointer in type expression {raw_text:?}; preserving raw text only");
                    return None;
                }
                pointer_const = true;
                TypeExpr::Const(Box::new(expression))
            }
            Rule::volatile_qualifier => {
                if pointer_volatile {
                    warn!("Duplicate volatile qualifier on pointer in type expression {raw_text:?}; preserving raw text only");
                    return None;
                }
                pointer_volatile = true;
                TypeExpr::Volatile(Box::new(expression))
            }
            _ => return None,
        };
    }
    Some(expression)
}
