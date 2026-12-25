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

//! Type spelling and structural comparisons.

use super::type_names::{contains_literal, normalize_parameter_type, normalize_type_name};
use class_diagram::{QualifiedTypeName, TypeArgument, TypeDescription, TypeExpr, TypeNameSegment};

pub(crate) fn optional_types_match(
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

pub(crate) fn type_descriptions_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    if requires_rooted_structure_check(design, implementation) {
        return structured_type_descriptions_match(design, implementation);
    }

    comparison_types_match(&design.raw_text, &implementation.raw_text)
        || structured_type_descriptions_match(design, implementation)
}

pub(crate) fn type_has_rooted_name(expression: &TypeExpr) -> bool {
    match expression {
        TypeExpr::Builtin(_) => false,
        TypeExpr::NamedType(name) => qualified_type_name_has_rooted_name(name),
        TypeExpr::Template { name, arguments } => {
            qualified_type_name_has_rooted_name(name) || type_arguments_have_rooted_name(arguments)
        }
        TypeExpr::Array { element, .. }
        | TypeExpr::Pointer(element)
        | TypeExpr::Reference(element)
        | TypeExpr::RValueReference(element)
        | TypeExpr::Const(element)
        | TypeExpr::Volatile(element) => type_has_rooted_name(element),
        TypeExpr::Function {
            return_type,
            parameter_types,
            ..
        } => type_has_rooted_name(return_type) || parameter_types.iter().any(type_has_rooted_name),
    }
}

fn requires_rooted_structure_check(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    implementation.expression.is_some()
        && design.expression.as_ref().is_some_and(type_has_rooted_name)
}

fn qualified_type_name_has_rooted_name(name: &QualifiedTypeName) -> bool {
    name.is_global
        || name.segments.iter().any(|segment| match segment {
            TypeNameSegment::Identifier(_) => false,
            TypeNameSegment::Template { arguments, .. } => {
                type_arguments_have_rooted_name(arguments)
            }
        })
}

fn type_arguments_have_rooted_name(arguments: &[TypeArgument]) -> bool {
    arguments.iter().any(|argument| match argument {
        TypeArgument::Type(expression) => type_has_rooted_name(expression),
        TypeArgument::Value(_) => false,
    })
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

pub(crate) fn optional_parameter_types_match(
    design: &Option<TypeDescription>,
    implementation: &Option<TypeDescription>,
) -> bool {
    match (design.as_ref(), implementation.as_ref()) {
        (None, None) => true,
        (Some(design), Some(implementation)) => {
            if requires_rooted_structure_check(design, implementation) {
                return structured_parameter_type_descriptions_match(design, implementation);
            }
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
    let exact_match =
        if contains_literal(&design.raw_text) || contains_literal(&implementation.raw_text) {
            design.raw_text == implementation.raw_text
        } else {
            normalize_parameter_type(&design.raw_text)
                == normalize_parameter_type(&implementation.raw_text)
        };
    if !exact_match {
        return false;
    }
    if requires_rooted_structure_check(design, implementation) {
        return structured_parameter_type_descriptions_match(design, implementation);
    }
    true
}

pub(crate) fn optional_parameter_types_exact_match(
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
            if type_expressions_match(design, implementation, true, false)
    )
}

fn structured_parameter_type_descriptions_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
) -> bool {
    matches!(
        (&design.expression, &implementation.expression),
        (Some(design), Some(implementation))
            if type_expressions_match(design, implementation, true, true)
    )
}

fn split_top_level_cv(mut expression: &TypeExpr) -> (&TypeExpr, bool, bool) {
    let (mut has_top_level_const, mut has_top_level_volatile) = (false, false);
    loop {
        match expression {
            TypeExpr::Const(inner) => {
                has_top_level_const = true;
                expression = inner;
            }
            TypeExpr::Volatile(inner) => {
                has_top_level_volatile = true;
                expression = inner;
            }
            _ => return (expression, has_top_level_const, has_top_level_volatile),
        }
    }
}

fn top_level_cv_matches(
    (design, design_has_top_level_const, design_has_top_level_volatile): (&TypeExpr, bool, bool),
    (implementation, implementation_has_top_level_const, implementation_has_top_level_volatile): (
        &TypeExpr,
        bool,
        bool,
    ),
    is_parameter_top_level: bool,
) -> bool {
    let ignores_const = is_parameter_top_level
        && matches!(
            design,
            TypeExpr::Builtin(_)
                | TypeExpr::NamedType(_)
                | TypeExpr::Template { .. }
                | TypeExpr::Pointer(_)
        )
        && matches!(
            implementation,
            TypeExpr::Builtin(_)
                | TypeExpr::NamedType(_)
                | TypeExpr::Template { .. }
                | TypeExpr::Pointer(_)
        );
    design_has_top_level_volatile == implementation_has_top_level_volatile
        && (ignores_const || design_has_top_level_const == implementation_has_top_level_const)
}

/// Prefix omission crosses outer decorators, never a nested type boundary.
pub(crate) fn type_expressions_match(
    design: &TypeExpr,
    implementation: &TypeExpr,
    allow_trailing_argument_omission: bool,
    is_parameter_top_level: bool,
) -> bool {
    let design_cv = split_top_level_cv(design);
    let implementation_cv = split_top_level_cv(implementation);
    if !top_level_cv_matches(design_cv, implementation_cv, is_parameter_top_level) {
        return false;
    }
    let (design, _, _) = design_cv;
    let (implementation, _, _) = implementation_cv;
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
                && type_arguments_match(
                    design_arguments,
                    implementation_arguments,
                    allow_trailing_argument_omission,
                )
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
                && type_expressions_match(design_element, implementation_element, false, false)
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
                && type_expressions_match(design_return, implementation_return, false, false)
                && design_parameters.len() == implementation_parameters.len()
                && design_parameters.iter().zip(implementation_parameters).all(
                    |(design, implementation)| {
                        type_expressions_match(design, implementation, false, true)
                    },
                )
        }
        (TypeExpr::Pointer(design), TypeExpr::Pointer(implementation))
        | (TypeExpr::Reference(design), TypeExpr::Reference(implementation))
        | (TypeExpr::RValueReference(design), TypeExpr::RValueReference(implementation)) => {
            type_expressions_match(
                design,
                implementation,
                allow_trailing_argument_omission,
                false,
            )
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
    if design.is_global && design.segments.len() != implementation.segments.len() {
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
                && type_arguments_match(design_arguments, implementation_arguments, false)
        }
        _ => false,
    }
}

fn type_arguments_match(
    design: &[TypeArgument],
    implementation: &[TypeArgument],
    allow_trailing_argument_omission: bool,
) -> bool {
    (design.len() == implementation.len()
        || (allow_trailing_argument_omission
            && !design.is_empty()
            && design.len() < implementation.len()))
        && design
            .iter()
            .zip(implementation)
            .all(|(design, implementation)| match (design, implementation) {
                (TypeArgument::Type(design), TypeArgument::Type(implementation)) => {
                    type_expressions_match(design, implementation, false, false)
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

    fn named_type(segments: &[&str]) -> TypeExpr {
        TypeExpr::NamedType(QualifiedTypeName {
            segments: segments
                .iter()
                .map(|segment| TypeNameSegment::Identifier((*segment).to_string()))
                .collect(),
            is_global: false,
        })
    }

    #[test]
    fn namespace_identifier_boundaries_are_preserved_in_type_comparisons() {
        let boxed = |argument| TypeExpr::Template {
            name: QualifiedTypeName {
                segments: vec!["Box".into()],
                is_global: false,
            },
            arguments: vec![TypeArgument::Type(argument)],
        };
        let cases = [
            (
                ("std::string", named_type(&["std", "string"])),
                ("string", named_type(&["string"])),
                true,
            ),
            (
                ("mystd::X", named_type(&["mystd", "X"])),
                ("myX", named_type(&["myX"])),
                false,
            ),
            (
                ("Box<mystd::X>", boxed(named_type(&["mystd", "X"]))),
                ("Box<myX>", boxed(named_type(&["myX"]))),
                false,
            ),
        ];
        for ((design_text, design_expr), (implementation_text, implementation_expr), expected) in
            cases
        {
            for (design_has_expression, implementation_has_expression) in
                [(true, true), (true, false), (false, true), (false, false)]
            {
                let design = TypeDescription {
                    raw_text: design_text.to_string(),
                    expression: design_has_expression.then(|| design_expr.clone()),
                };
                let implementation = TypeDescription {
                    raw_text: implementation_text.to_string(),
                    expression: implementation_has_expression.then(|| implementation_expr.clone()),
                };
                assert_eq!(
                    type_descriptions_match(&design, &implementation),
                    expected,
                    "{design:?} vs {implementation:?}"
                );
                assert_eq!(
                    optional_parameter_types_match(
                        &Some(design.clone()),
                        &Some(implementation.clone())
                    ),
                    expected,
                    "{design:?} vs {implementation:?}"
                );
            }
        }
    }

    #[test]
    fn outer_template_prefix_preserves_directional_names_and_root_constraints() {
        let template = |segments: &[&str], is_global, count| TypeExpr::Template {
            name: QualifiedTypeName {
                segments: segments.iter().map(|segment| (*segment).into()).collect(),
                is_global,
            },
            arguments: (0..count)
                .map(|index| TypeArgument::Value(index.to_string()))
                .collect(),
        };
        let short = template(&["Box"], false, 1);
        let complete = template(&["ns", "Box"], false, 2);
        assert!(type_expressions_match(&short, &complete, true, false));
        assert!(!type_expressions_match(&complete, &short, true, false));
        assert!(!type_expressions_match(
            &template(&["Box"], true, 1),
            &complete,
            true,
            false
        ));
        assert!(type_expressions_match(
            &template(&["ns", "Box"], true, 1),
            &complete,
            true,
            false
        ));
        assert!(!type_expressions_match(&short, &complete, false, false));
    }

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
    fn rooted_design_types_do_not_match_namespace_suffixes() {
        let rooted_payload = TypeExpr::NamedType(QualifiedTypeName {
            segments: vec!["Payload".into()],
            is_global: true,
        });
        let root_implementation = TypeDescription {
            raw_text: "Payload&".to_string(),
            expression: Some(TypeExpr::Reference(Box::new(named_type(&["Payload"])))),
        };
        let scoped_implementation = TypeDescription {
            raw_text: "Payload&".to_string(),
            expression: Some(TypeExpr::Reference(Box::new(named_type(&[
                "vehicle", "Payload",
            ])))),
        };
        for raw_text in [".Payload&", "::Payload&"] {
            let design = TypeDescription {
                raw_text: raw_text.to_string(),
                expression: Some(TypeExpr::Reference(Box::new(rooted_payload.clone()))),
            };
            assert!(type_descriptions_match(&design, &root_implementation));
            assert!(!type_descriptions_match(&design, &scoped_implementation));
            assert!(optional_parameter_types_match(
                &Some(design.clone()),
                &Some(root_implementation.clone()),
            ));
            assert!(!parameter_type_descriptions_exact_match(
                &design,
                &scoped_implementation,
            ));
            assert!(!optional_parameter_types_match(
                &Some(design),
                &Some(scoped_implementation.clone()),
            ));
        }

        let nested = |element| TypeExpr::Template {
            name: QualifiedTypeName {
                segments: vec!["Box".into()],
                is_global: false,
            },
            arguments: vec![TypeArgument::Type(TypeExpr::Pointer(Box::new(element)))],
        };
        let design = TypeDescription {
            raw_text: "Box<.Payload*>".to_string(),
            expression: Some(nested(rooted_payload)),
        };
        let implementation = TypeDescription {
            raw_text: "Box<Payload*>".to_string(),
            expression: Some(nested(named_type(&["vehicle", "Payload"]))),
        };
        assert!(!type_descriptions_match(&design, &implementation));
        assert!(!optional_parameter_types_match(
            &Some(design.clone()),
            &Some(implementation.clone()),
        ));
    }

    #[test]
    fn rooted_types_use_existing_text_comparison_when_implementation_structure_is_missing() {
        let payload = TypeExpr::NamedType(QualifiedTypeName {
            segments: vec!["Payload".into()],
            is_global: true,
        });
        let reference = TypeExpr::Reference(Box::new(payload.clone()));
        for (raw_text, expression, implementation_text, expected) in [
            ("::Payload&", reference.clone(), "Payload &", true),
            (".Payload&", reference.clone(), ".Payload&", true),
            ("::Payload&", reference, "ns::Payload&", false),
            (
                "Box<::Payload*>",
                TypeExpr::Template {
                    name: QualifiedTypeName {
                        segments: vec!["Box".into()],
                        is_global: false,
                    },
                    arguments: vec![TypeArgument::Type(TypeExpr::Pointer(Box::new(payload)))],
                },
                "Box<Payload*>",
                false,
            ),
        ] {
            let design = TypeDescription {
                raw_text: raw_text.to_string(),
                expression: Some(expression),
            };
            let implementation = TypeDescription::from(implementation_text);
            assert_eq!(type_descriptions_match(&design, &implementation), expected);
            assert_eq!(
                optional_parameter_types_match(
                    &Some(design.clone()),
                    &Some(implementation.clone()),
                ),
                expected,
            );
            assert_eq!(
                parameter_type_descriptions_exact_match(&design, &implementation),
                expected,
            );
        }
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
