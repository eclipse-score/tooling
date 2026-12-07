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

//! Type spelling and structural comparisons for class implementation validation.

use crate::models::type_names::{contains_literal, normalize_parameter_type, normalize_type_name};
use class_diagram::{QualifiedTypeName, TypeArgument, TypeDescription, TypeExpr, TypeNameSegment};

pub(in crate::validators) fn optional_types_match(
    design: &Option<TypeDescription>,
    implementation: &Option<TypeDescription>,
) -> bool {
    match (design.as_ref(), implementation.as_ref()) {
        (None, None) => true,
        (Some(design), Some(implementation)) => type_descriptions_match(design, implementation),
        _ => false,
    }
}

/// Implementation type spellings to compare. Resolved qualified names are
/// disabled: the resolver also expands aliases and defaulted template
/// arguments, which this validator must not accept.
#[allow(dead_code)]
fn implementation_spellings(ty: &TypeDescription) -> impl Iterator<Item = String> {
    std::iter::once(ty.raw_text.clone())
    // .chain(ty.expression.as_ref().and_then(render_type_expr))
}

/// C++ spelling of a resolved type; `None` for function types.
#[allow(dead_code)]
fn render_type_expr(expression: &TypeExpr) -> Option<String> {
    Some(match expression {
        TypeExpr::Builtin(name) => name.clone(),
        TypeExpr::NamedType(name) => render_qualified_type_name(name)?,
        TypeExpr::Template { name, arguments } => format!(
            "{}<{}>",
            render_qualified_type_name(name)?,
            render_type_arguments(arguments)?
        ),
        TypeExpr::Array { element, size } => {
            format!(
                "{}[{}]",
                render_type_expr(element)?,
                size.as_deref().unwrap_or("")
            )
        }
        TypeExpr::Function { .. } => return None,
        TypeExpr::Pointer(inner) => format!("{}*", render_type_expr(inner)?),
        TypeExpr::Reference(inner) => format!("{}&", render_type_expr(inner)?),
        TypeExpr::RValueReference(inner) => format!("{}&&", render_type_expr(inner)?),
        TypeExpr::Const(inner) => render_cv("const", inner)?,
        TypeExpr::Volatile(inner) => render_cv("volatile", inner)?,
    })
}

fn render_cv(qualifier: &str, inner: &TypeExpr) -> Option<String> {
    let rendered = render_type_expr(inner)?;
    Some(if matches!(inner, TypeExpr::Pointer(_)) {
        format!("{rendered} {qualifier}")
    } else {
        format!("{qualifier} {rendered}")
    })
}

fn render_qualified_type_name(name: &QualifiedTypeName) -> Option<String> {
    let segments = name
        .segments
        .iter()
        .map(|segment| match segment {
            TypeNameSegment::Identifier(identifier) => Some(identifier.clone()),
            TypeNameSegment::Template { name, arguments } => {
                Some(format!("{name}<{}>", render_type_arguments(arguments)?))
            }
        })
        .collect::<Option<Vec<_>>>()?;
    Some(segments.join("::"))
}

fn render_type_arguments(arguments: &[TypeArgument]) -> Option<String> {
    let rendered = arguments
        .iter()
        .map(|argument| match argument {
            TypeArgument::Type(ty) => render_type_expr(ty),
            TypeArgument::Value(value) => Some(value.clone()),
        })
        .collect::<Option<Vec<_>>>()?;
    Some(rendered.join(", "))
}

pub(in crate::validators) fn type_descriptions_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    comparison_types_match(&design.raw_text, &implementation.raw_text)
        || structured_type_descriptions_match(design, implementation)
}

fn comparison_types_match(design: &str, implementation: &str) -> bool {
    // Conservative literal detection also covers raw and character literals.
    // Never rewrite namespaces, punctuation or whitespace inside their contents.
    if contains_literal(design) || contains_literal(implementation) {
        design == implementation
    } else {
        normalize_type_name(design) == normalize_type_name(implementation)
    }
}

pub(in crate::validators) fn optional_parameter_types_match(
    design: &Option<TypeDescription>,
    implementation: &Option<TypeDescription>,
) -> bool {
    match (design.as_ref(), implementation.as_ref()) {
        (None, None) => true,
        (Some(design), Some(implementation)) => {
            parameter_type_descriptions_exact_match(design, implementation)
                || structured_parameter_type_descriptions_match(design, implementation)
        }
        _ => false,
    }
}

fn parameter_type_descriptions_exact_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    if contains_literal(&design.raw_text) || contains_literal(&implementation.raw_text) {
        design.raw_text == implementation.raw_text
    } else {
        normalize_parameter_type(&design.raw_text)
            == normalize_parameter_type(&implementation.raw_text)
    }
}

pub(in crate::validators) fn optional_parameter_types_exact_match(
    design: &Option<TypeDescription>,
    implementation: &Option<TypeDescription>,
) -> bool {
    match (design.as_ref(), implementation.as_ref()) {
        (None, None) => true,
        (Some(design), Some(implementation)) => {
            parameter_type_descriptions_exact_match(design, implementation)
        }
        _ => false,
    }
}

fn structured_type_descriptions_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    matches!(
        (&design.expression, &implementation.expression),
        (Some(design), Some(implementation))
            if type_expressions_match_with_suffix(design, implementation)
    )
}

fn structured_parameter_type_descriptions_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    matches!(
        (&design.expression, &implementation.expression),
        (Some(design), Some(implementation))
            if type_expressions_match_with_suffix(
                strip_top_level_const(design),
                strip_top_level_const(implementation)
            )
    )
}

fn strip_top_level_const(type_expression: &TypeExpr) -> &TypeExpr {
    match type_expression {
        TypeExpr::Const(inner) => strip_top_level_const(inner),
        _ => type_expression,
    }
}

fn type_expressions_match_with_suffix(design: &TypeExpr, implementation: &TypeExpr) -> bool {
    match (design, implementation) {
        (TypeExpr::Builtin(design), TypeExpr::Builtin(implementation)) => {
            normalize_type_name(design) == normalize_type_name(implementation)
        }
        (TypeExpr::NamedType(design), TypeExpr::NamedType(implementation)) => {
            qualified_type_names_match_with_suffix(design, implementation)
        }
        (
            TypeExpr::Template {
                name: design_name,
                arguments: design_arguments,
            },
            TypeExpr::Template {
                name: implementation_name,
                arguments: implementation_arguments,
            },
        ) => {
            qualified_type_names_match_with_suffix(design_name, implementation_name)
                && type_arguments_match_with_suffix(design_arguments, implementation_arguments)
        }
        (
            TypeExpr::Array {
                element: design_element,
                size: design_size,
            },
            TypeExpr::Array {
                element: implementation_element,
                size: implementation_size,
            },
        ) => {
            design_size == implementation_size
                && type_expressions_match_with_suffix(design_element, implementation_element)
        }
        (
            TypeExpr::Function {
                return_type: design_return,
                parameter_types: design_parameters,
                is_variadic: design_variadic,
                is_noexcept: design_noexcept,
            },
            TypeExpr::Function {
                return_type: implementation_return,
                parameter_types: implementation_parameters,
                is_variadic: implementation_variadic,
                is_noexcept: implementation_noexcept,
            },
        ) => {
            design_variadic == implementation_variadic
                && design_noexcept == implementation_noexcept
                && type_expressions_match_with_suffix(design_return, implementation_return)
                && design_parameters.len() == implementation_parameters.len()
                && design_parameters.iter().zip(implementation_parameters).all(
                    |(design, implementation)| {
                        type_expressions_match_with_suffix(design, implementation)
                    },
                )
        }
        (TypeExpr::Pointer(design), TypeExpr::Pointer(implementation))
        | (TypeExpr::Reference(design), TypeExpr::Reference(implementation))
        | (TypeExpr::RValueReference(design), TypeExpr::RValueReference(implementation))
        | (TypeExpr::Const(design), TypeExpr::Const(implementation))
        | (TypeExpr::Volatile(design), TypeExpr::Volatile(implementation)) => {
            type_expressions_match_with_suffix(design, implementation)
        }
        _ => false,
    }
}

fn qualified_type_names_match_with_suffix(
    design: &QualifiedTypeName,
    implementation: &QualifiedTypeName,
) -> bool {
    if design.segments.is_empty() || design.segments.len() > implementation.segments.len() {
        return false;
    }
    design
        .segments
        .iter()
        .zip(&implementation.segments[implementation.segments.len() - design.segments.len()..])
        .all(|(design, implementation)| {
            type_name_segments_match_with_suffix(design, implementation)
        })
}

fn type_name_segments_match_with_suffix(
    design: &TypeNameSegment,
    implementation: &TypeNameSegment,
) -> bool {
    match (design, implementation) {
        (TypeNameSegment::Identifier(design), TypeNameSegment::Identifier(implementation)) => {
            design == implementation
        }
        (
            TypeNameSegment::Template {
                name: design_name,
                arguments: design_arguments,
            },
            TypeNameSegment::Template {
                name: implementation_name,
                arguments: implementation_arguments,
            },
        ) => {
            design_name == implementation_name
                && type_arguments_match_with_suffix(design_arguments, implementation_arguments)
        }
        _ => false,
    }
}

fn type_arguments_match_with_suffix(
    design: &[TypeArgument],
    implementation: &[TypeArgument],
) -> bool {
    design.len() == implementation.len()
        && design
            .iter()
            .zip(implementation)
            .all(|(design, implementation)| match (design, implementation) {
                (TypeArgument::Type(design), TypeArgument::Type(implementation)) => {
                    type_expressions_match_with_suffix(design, implementation)
                }
                (TypeArgument::Value(design), TypeArgument::Value(implementation)) => {
                    design == implementation
                }
                _ => false,
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_literal_arguments_match_only_identical_values() {
        let tag = |raw_text: &str, segments: &[&str], value: &str| TypeDescription {
            raw_text: raw_text.to_string(),
            expression: Some(TypeExpr::Template {
                name: QualifiedTypeName {
                    segments: segments.iter().map(|segment| (*segment).into()).collect(),
                    is_global: false,
                },
                arguments: vec![TypeArgument::Value(value.to_string())],
            }),
        };
        let design = tag("Tag<'a'>", &["Tag"], "'a'");
        let matching = tag("ns::Tag<'a'>", &["ns", "Tag"], "'a'");
        let different = tag("ns::Tag<'b'>", &["ns", "Tag"], "'b'");

        assert!(type_descriptions_match(&design, &matching));
        assert!(!type_descriptions_match(&design, &different));
        assert!(optional_parameter_types_match(
            &Some(design.clone()),
            &Some(matching.clone())
        ));
        assert!(!optional_parameter_types_match(
            &Some(design.clone()),
            &Some(different)
        ));
        assert!(!structured_type_descriptions_match(
            &design,
            &TypeDescription::from("ns::Tag<'a'>")
        ));
        assert!(!structured_parameter_type_descriptions_match(
            &TypeDescription::from("Tag<'a'>"),
            &matching
        ));
    }

    #[test]
    fn optional_types_require_matching_presence() {
        assert!(optional_types_match(&None, &None));
        assert!(!optional_types_match(&None, &Some("int".into())));
        assert!(!optional_types_match(&Some("int".into()), &None));
    }

    #[test]
    fn literal_bearing_types_are_compared_raw_without_namespace_rewriting() {
        for (design, implementation) in [
            ("Tag<\"std::a.b\">", "Tag<\"a::b\">"),
            ("Tag<'.'>", "Tag<'::'>"),
            ("Tag<R\"x(std::a.b * &)x\">", "Tag<R\"x(a::b*&)x\">"),
            ("Tag<' '>", "Tag<'\\t'>"),
            ("Tag<\"a * b\">", "Tag<\"a*b\">"),
            ("std::Tag<\"value\">", "Tag<\"value\">"),
            (" Tag<\"value\">", "Tag<\"value\">"),
            ("Tag<\"a  b\">", "Tag<\"a b\">"),
        ] {
            assert!(comparison_types_match(design, design));
            assert!(!comparison_types_match(design, implementation));
        }
    }
}
