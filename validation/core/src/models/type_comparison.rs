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

//! Shared type-comparison helpers used by validators.

use crate::models::type_names::{
    contains_literal, normalize_non_type_template_parameter_type, normalize_parameter_type,
    normalize_type_name,
};
use class_diagram::{QualifiedTypeName, TypeArgument, TypeDescription, TypeExpr, TypeNameSegment};

pub(crate) fn type_descriptions_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    match (&design.expression, &implementation.expression) {
        // Prefer semantic equality when both sides expose parsed type expressions.
        // Keep raw-text normalization as a compatibility fallback for partially
        // resolved extractor outputs that still render equivalent source text.
        (Some(design_expression), Some(implementation_expression)) => {
            type_expressions_match(design_expression, implementation_expression)
                || comparison_types_match(&design.raw_text, &implementation.raw_text)
        }
        _ => comparison_types_match(&design.raw_text, &implementation.raw_text),
    }
}

pub(crate) fn parameter_type_descriptions_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    if parameter_types_comparison_match(&design.raw_text, &implementation.raw_text) {
        return true;
    }

    match (&design.expression, &implementation.expression) {
        // Parameter matching keeps legacy top-level-const compatibility first,
        // then uses semantic equality when raw spellings are not compatible.
        (Some(design_expression), Some(implementation_expression)) => {
            type_expressions_match(design_expression, implementation_expression)
        }
        _ => false,
    }
}

pub(crate) fn comparison_types_match(design: &str, implementation: &str) -> bool {
    // Conservative literal detection also covers raw and character literals.
    // Never rewrite namespaces, punctuation or whitespace inside their contents.
    if contains_literal(design) || contains_literal(implementation) {
        design == implementation
    } else {
        normalize_type_name(design) == normalize_type_name(implementation)
    }
}

fn parameter_types_comparison_match(design: &str, implementation: &str) -> bool {
    if contains_literal(design) || contains_literal(implementation) {
        design == implementation
    } else {
        normalize_parameter_type(design) == normalize_parameter_type(implementation)
    }
}

fn type_expressions_match(design: &TypeExpr, implementation: &TypeExpr) -> bool {
    match (design, implementation) {
        (TypeExpr::Builtin(design), TypeExpr::Builtin(implementation)) => {
            normalize_type_name(design) == normalize_type_name(implementation)
        }
        (TypeExpr::NamedType(design), TypeExpr::NamedType(implementation)) => {
            qualified_type_names_match(design, implementation)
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
            qualified_type_names_match(design_name, implementation_name)
                && type_arguments_match(design_arguments, implementation_arguments)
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
                && type_expressions_match(design_element, implementation_element)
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
                && type_expressions_match(design_return, implementation_return)
                && design_parameters.len() == implementation_parameters.len()
                && design_parameters
                    .iter()
                    .zip(implementation_parameters)
                    .all(|(design, implementation)| type_expressions_match(design, implementation))
        }
        (TypeExpr::Pointer(design), TypeExpr::Pointer(implementation))
        | (TypeExpr::Reference(design), TypeExpr::Reference(implementation))
        | (TypeExpr::RValueReference(design), TypeExpr::RValueReference(implementation))
        | (TypeExpr::Const(design), TypeExpr::Const(implementation))
        | (TypeExpr::Volatile(design), TypeExpr::Volatile(implementation)) => {
            type_expressions_match(design, implementation)
        }
        _ => false,
    }
}

fn type_arguments_match(design: &[TypeArgument], implementation: &[TypeArgument]) -> bool {
    design.len() == implementation.len()
        && design
            .iter()
            .zip(implementation)
            .all(|(design, implementation)| match (design, implementation) {
                (TypeArgument::Type(design), TypeArgument::Type(implementation)) => {
                    type_expressions_match(design, implementation)
                }
                (TypeArgument::Value(design), TypeArgument::Value(implementation)) => {
                    normalize_non_type_template_parameter_type(design)
                        == normalize_non_type_template_parameter_type(implementation)
                }
                _ => false,
            })
}

fn qualified_type_names_match(
    design: &QualifiedTypeName,
    implementation: &QualifiedTypeName,
) -> bool {
    let (shorter, longer) = if design.segments.len() <= implementation.segments.len() {
        (
            design.segments.as_slice(),
            implementation.segments.as_slice(),
        )
    } else {
        (
            implementation.segments.as_slice(),
            design.segments.as_slice(),
        )
    };

    // Qualified names match when either segment path is a suffix of the other.
    shorter
        .iter()
        .zip(&longer[longer.len() - shorter.len()..])
        .all(|(design, implementation)| type_name_segments_match(design, implementation))
}

fn type_name_segments_match(design: &TypeNameSegment, implementation: &TypeNameSegment) -> bool {
    match (design, implementation) {
        (TypeNameSegment::Identifier(design), TypeNameSegment::Identifier(implementation)) => {
            normalize_type_name(design) == normalize_type_name(implementation)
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
            normalize_type_name(design_name) == normalize_type_name(implementation_name)
                && type_arguments_match(design_arguments, implementation_arguments)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameter_types_keep_legacy_normalization_before_expression_check() {
        let design = TypeDescription {
            raw_text: "const int".to_string(),
            expression: Some(TypeExpr::Const(Box::new(TypeExpr::Builtin(
                "int".to_string(),
            )))),
        };
        let implementation = TypeDescription {
            raw_text: "int".to_string(),
            expression: Some(TypeExpr::Builtin("int".to_string())),
        };

        assert!(parameter_type_descriptions_match(&design, &implementation));
    }

    #[test]
    fn type_description_matching_prefers_expression_for_non_parameter_types() {
        let design = TypeDescription {
            raw_text: "std::uint8_t".to_string(),
            expression: Some(TypeExpr::Builtin("int".to_string())),
        };
        let implementation = TypeDescription {
            raw_text: "std::int32_t".to_string(),
            expression: Some(TypeExpr::Builtin("int".to_string())),
        };

        assert!(type_descriptions_match(&design, &implementation));
    }

    #[test]
    fn type_description_matching_falls_back_to_raw_text_when_expression_missing() {
        let design = TypeDescription {
            raw_text: "std::uint8_t".to_string(),
            expression: Some(TypeExpr::Builtin("int".to_string())),
        };
        let implementation = TypeDescription {
            raw_text: "uint8_t".to_string(),
            expression: None,
        };

        assert!(type_descriptions_match(&design, &implementation));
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
            assert_eq!(normalize_non_type_template_parameter_type(design), design);
            assert_ne!(
                normalize_non_type_template_parameter_type(design),
                normalize_non_type_template_parameter_type(implementation)
            );
        }
    }
}
