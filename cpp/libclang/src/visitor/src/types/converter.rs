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

use class_diagram::{QualifiedTypeName, TypeArgument, TypeDescription, TypeExpr, TypeNameSegment};
use cpp_semantics::{ResolvedNameSegment, ResolvedTemplateArgument, ResolvedType};
use std::collections::HashMap;

pub(crate) fn describe_type(raw_text: String, resolved: &ResolvedType) -> TypeDescription {
    TypeDescription {
        raw_text,
        expression: to_type_expr(resolved),
    }
}

pub(crate) fn describe_template_default(raw_text: String, tokens: &[String]) -> TypeDescription {
    describe_template_default_with_references(raw_text, tokens, &HashMap::new())
}

pub(crate) fn describe_template_default_with_references(
    raw_text: String,
    tokens: &[String],
    references: &HashMap<usize, String>,
) -> TypeDescription {
    let tokens = tokens
        .iter()
        .enumerate()
        .flat_map(|(index, token)| {
            if token.bytes().all(|byte| byte == b'>') {
                vec![(">", index); token.len()]
            } else {
                vec![(token.as_str(), index)]
            }
        })
        .collect::<Vec<_>>();
    let mut parser = DefaultTypeParser {
        tokens: &tokens,
        position: 0,
        references,
    };
    let expression = parser
        .parse_type(0)
        .filter(|_| parser.position == tokens.len());
    TypeDescription {
        raw_text,
        expression,
    }
}

// Default-type cursors expose references to parts of the type, not its complete type.
struct DefaultTypeParser<'a> {
    tokens: &'a [(&'a str, usize)],
    position: usize,
    references: &'a HashMap<usize, String>,
}

impl DefaultTypeParser<'_> {
    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.position).map(|(token, _)| *token)
    }

    fn take(&mut self, token: &str) -> bool {
        if self.peek() == Some(token) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn parse_type(&mut self, depth: usize) -> Option<TypeExpr> {
        if depth >= 64 {
            return None;
        }
        let mut qualifiers = (false, false);
        self.parse_cv_qualifiers(&mut qualifiers, true)?;
        let expression = self.parse_named_or_builtin_type(depth)?;
        self.parse_cv_qualifiers(&mut qualifiers, false)?;
        let mut expression = Self::apply_cv_qualifiers(expression, qualifiers);
        while self.take("*") {
            expression = TypeExpr::Pointer(Box::new(expression));
            let mut qualifiers = (false, false);
            self.parse_cv_qualifiers(&mut qualifiers, false)?;
            expression = Self::apply_cv_qualifiers(expression, qualifiers);
        }
        if self.take("&&") {
            expression = TypeExpr::RValueReference(Box::new(expression));
        } else if self.take("&") {
            expression = TypeExpr::Reference(Box::new(expression));
        }
        Some(expression)
    }

    fn parse_cv_qualifiers(
        &mut self,
        qualifiers: &mut (bool, bool),
        allow_typename: bool,
    ) -> Option<()> {
        loop {
            let qualifier = match self.peek() {
                Some("typename") if allow_typename => {
                    self.position += 1;
                    continue;
                }
                Some("const") => &mut qualifiers.0,
                Some("volatile") => &mut qualifiers.1,
                _ => return Some(()),
            };
            self.position += 1;
            if *qualifier {
                return None;
            }
            *qualifier = true;
        }
    }

    fn apply_cv_qualifiers(mut expression: TypeExpr, qualifiers: (bool, bool)) -> TypeExpr {
        if qualifiers.0 {
            expression = TypeExpr::Const(Box::new(expression));
        }
        if qualifiers.1 {
            expression = TypeExpr::Volatile(Box::new(expression));
        }
        expression
    }

    fn parse_named_or_builtin_type(&mut self, depth: usize) -> Option<TypeExpr> {
        const BUILTIN_WORDS: &[&str] = &[
            "void", "bool", "char", "wchar_t", "char8_t", "char16_t", "char32_t", "short", "int",
            "long", "signed", "unsigned", "float", "double",
        ];
        if self
            .peek()
            .is_some_and(|token| BUILTIN_WORDS.contains(&token))
        {
            let start = self.position;
            while self
                .peek()
                .is_some_and(|token| BUILTIN_WORDS.contains(&token))
            {
                self.position += 1;
            }
            return Some(TypeExpr::Builtin(
                self.tokens[start..self.position]
                    .iter()
                    .map(|(token, _)| *token)
                    .collect::<Vec<_>>()
                    .join(" "),
            ));
        }
        let mut name = QualifiedTypeName {
            segments: Vec::new(),
            is_global: self.take("::"),
        };
        loop {
            let identifier = self.peek()?;
            if !is_identifier(identifier)
                || matches!(
                    identifier,
                    "decltype" | "auto" | "template" | "class" | "struct"
                )
            {
                return None;
            }
            let identifier = identifier.to_string();
            // A referenced declaration replaces only a plain owner path, never template arguments.
            if name
                .segments
                .iter()
                .all(|segment| matches!(segment, TypeNameSegment::Identifier(_)))
            {
                if let Some(resolved) = self
                    .references
                    .get(&self.tokens[self.position].1)
                    .and_then(|name| qualified_name(name))
                {
                    name.segments = resolved.segments;
                    name.segments.pop();
                }
            }
            self.position += 1;
            if self.take("<") {
                let arguments = self.parse_template_arguments(depth + 1)?;
                if self.peek() != Some("::") {
                    name.segments.push(TypeNameSegment::Identifier(identifier));
                    return Some(TypeExpr::Template { name, arguments });
                }
                name.segments.push(TypeNameSegment::Template {
                    name: identifier,
                    arguments,
                });
            } else {
                name.segments.push(TypeNameSegment::Identifier(identifier));
            }
            if !self.take("::") {
                return Some(TypeExpr::NamedType(name));
            }
            self.take("template");
        }
    }

    fn parse_template_arguments(&mut self, depth: usize) -> Option<Vec<TypeArgument>> {
        let mut arguments = Vec::new();
        if self.take(">") {
            return Some(arguments);
        }
        loop {
            let token = self.peek()?;
            let argument = if token.starts_with(|character: char| character.is_ascii_digit())
                || matches!(token, "true" | "false")
                || token.contains(['\'', '"'])
            {
                let argument = TypeArgument::Value(token.to_string());
                self.position += 1;
                argument
            } else {
                TypeArgument::Type(self.parse_type(depth)?)
            };
            arguments.push(argument);
            if self.take(">") {
                return Some(arguments);
            }
            if !self.take(",") {
                return None;
            }
        }
    }
}

fn to_type_expr(resolved: &ResolvedType) -> Option<TypeExpr> {
    Some(match resolved {
        ResolvedType::Builtin(name) => TypeExpr::Builtin(name.clone()),
        ResolvedType::UserDefined(name) | ResolvedType::TemplateTypeParameter(name) => {
            TypeExpr::NamedType(qualified_name(name)?)
        }
        ResolvedType::Template { base, args } => TypeExpr::Template {
            name: qualified_name(base)?,
            arguments: type_arguments(args)?,
        },
        ResolvedType::Qualified { segments, .. } | ResolvedType::Alias { name: segments, .. } => {
            TypeExpr::NamedType(QualifiedTypeName {
                segments: segments
                    .iter()
                    .map(|segment| match segment {
                        ResolvedNameSegment::Identifier(name) if is_identifier(name) => {
                            Some(TypeNameSegment::Identifier(name.clone()))
                        }
                        ResolvedNameSegment::Template { name, args } if is_identifier(name) => {
                            Some(TypeNameSegment::Template {
                                name: name.clone(),
                                arguments: type_arguments(args)?,
                            })
                        }
                        _ => None,
                    })
                    .collect::<Option<_>>()?,
                is_global: false,
            })
        }
        ResolvedType::Function {
            return_type,
            parameter_types,
            is_variadic,
            is_noexcept,
        } => TypeExpr::Function {
            return_type: Box::new(to_type_expr(return_type)?),
            parameter_types: parameter_types
                .iter()
                .map(to_type_expr)
                .collect::<Option<_>>()?,
            is_variadic: *is_variadic,
            is_noexcept: *is_noexcept,
        },
        ResolvedType::FunctionPointer(inner) | ResolvedType::Pointer(inner) => {
            TypeExpr::Pointer(Box::new(to_type_expr(inner)?))
        }
        ResolvedType::FunctionReference(inner) | ResolvedType::Reference(inner) => {
            TypeExpr::Reference(Box::new(to_type_expr(inner)?))
        }
        ResolvedType::RValueReference(inner) => {
            TypeExpr::RValueReference(Box::new(to_type_expr(inner)?))
        }
        ResolvedType::Const(inner) => TypeExpr::Const(Box::new(to_type_expr(inner)?)),
        ResolvedType::Volatile(inner) => TypeExpr::Volatile(Box::new(to_type_expr(inner)?)),
        ResolvedType::Array { element, size } => TypeExpr::Array {
            element: Box::new(to_type_expr(element)?),
            size: size.map(|size| size.to_string()),
        },
        ResolvedType::Unknown(_) | ResolvedType::Dependent(_) => return None,
    })
}

fn type_arguments(args: &[ResolvedTemplateArgument]) -> Option<Vec<TypeArgument>> {
    args.iter()
        .map(|argument| match argument {
            ResolvedTemplateArgument::Type(ty) => to_type_expr(ty).map(TypeArgument::Type),
            ResolvedTemplateArgument::Value(value) => Some(TypeArgument::Value(value.clone())),
        })
        .collect()
}

fn is_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(|first| {
        (first.is_ascii_alphabetic() || first == '_')
            && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
    })
}

fn qualified_name(name: &str) -> Option<QualifiedTypeName> {
    let segments = name.strip_prefix("::").unwrap_or(name).split("::");
    let segments = segments
        .map(|segment| is_identifier(segment).then(|| segment.into()))
        .collect::<Option<_>>()?;
    Some(QualifiedTypeName {
        segments,
        is_global: name.starts_with("::"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_with_refs(tokens: &[&str], refs: &[(usize, &str)]) -> TypeDescription {
        describe_template_default_with_references(
            "source spelling".into(),
            &tokens
                .iter()
                .map(|token| token.to_string())
                .collect::<Vec<_>>(),
            &refs
                .iter()
                .map(|(index, name)| (*index, name.to_string()))
                .collect(),
        )
    }

    #[test]
    fn default_references_preserve_templated_owners_and_unresolved_names() {
        assert_eq!(
            default_with_refs(
                &["Owner", "<", "T", ">", "::", "Nested"],
                &[(0, "outer::Owner"), (5, "outer::Owner::Nested")],
            )
            .expression,
            Some(TypeExpr::NamedType(QualifiedTypeName {
                segments: vec![
                    "outer".into(),
                    TypeNameSegment::Template {
                        name: "Owner".into(),
                        arguments: vec![TypeArgument::Type(TypeExpr::NamedType(
                            qualified_name("T").unwrap()
                        ))],
                    },
                    "Nested".into()
                ],
                is_global: false,
            }))
        );
        assert_eq!(
            default_with_refs(&["Unknown", "<", "T", ">"], &[]).expression,
            Some(TypeExpr::Template {
                name: qualified_name("Unknown").unwrap(),
                arguments: vec![TypeArgument::Type(TypeExpr::NamedType(
                    qualified_name("T").unwrap()
                ))],
            })
        );
    }

    #[test]
    fn describes_alias_names_without_expanding_their_targets() {
        let alias = ResolvedType::Alias {
            name: vec![
                ResolvedNameSegment::Identifier("a".into()),
                ResolvedNameSegment::Identifier("Alias".into()),
            ],
            target: Box::new(ResolvedType::Pointer(Box::new(ResolvedType::Builtin(
                "int".into(),
            )))),
        };
        let alias_expr = TypeExpr::NamedType(QualifiedTypeName {
            segments: vec!["a".into(), "Alias".into()],
            is_global: false,
        });
        for (raw, resolved, expected) in [
            ("Alias", alias.clone(), alias_expr.clone()),
            (
                "Alias &",
                ResolvedType::Reference(Box::new(alias.clone())),
                TypeExpr::Reference(Box::new(alias_expr.clone())),
            ),
            (
                "Box<Alias>",
                ResolvedType::Template {
                    base: "Box".into(),
                    args: vec![ResolvedTemplateArgument::Type(alias)],
                },
                TypeExpr::Template {
                    name: QualifiedTypeName {
                        segments: vec!["Box".into()],
                        is_global: false,
                    },
                    arguments: vec![TypeArgument::Type(alias_expr)],
                },
            ),
        ] {
            let description = describe_type(raw.into(), &resolved);
            assert_eq!(description.raw_text, raw);
            assert_eq!(description.expression, Some(expected));
        }
    }

    #[test]
    fn describes_each_template_owner_without_changing_raw_text() {
        let resolved = ResolvedType::Qualified {
            declaration_id: "demo::Owner::Nested".into(),
            segments: vec![
                ResolvedNameSegment::Identifier("demo".into()),
                ResolvedNameSegment::Template {
                    name: "Owner".into(),
                    args: vec![ResolvedTemplateArgument::Type(ResolvedType::Builtin(
                        "double".into(),
                    ))],
                },
                ResolvedNameSegment::Identifier("Nested".into()),
            ],
        };
        let description = describe_type("Owner<double>::Nested".into(), &resolved);
        assert_eq!(description.raw_text, "Owner<double>::Nested");
        assert_eq!(
            description.expression,
            Some(TypeExpr::NamedType(QualifiedTypeName {
                segments: vec![
                    "demo".into(),
                    TypeNameSegment::Template {
                        name: "Owner".into(),
                        arguments: vec![TypeArgument::Type(TypeExpr::Builtin("double".into()))],
                    },
                    "Nested".into(),
                ],
                is_global: false,
            }))
        );
    }

    #[test]
    fn describes_structured_types_without_rendering_raw_text() {
        let builtin = ResolvedType::Builtin("int".into());
        let const_pointer = ResolvedType::Const(Box::new(ResolvedType::Pointer(Box::new(
            ResolvedType::Volatile(Box::new(builtin.clone())),
        ))));
        let function = ResolvedType::Function {
            return_type: Box::new(builtin.clone()),
            parameter_types: vec![ResolvedType::Reference(Box::new(builtin.clone()))],
            is_variadic: true,
            is_noexcept: true,
        };
        let function_expr = TypeExpr::Function {
            return_type: Box::new(TypeExpr::Builtin("int".into())),
            parameter_types: vec![TypeExpr::Reference(Box::new(TypeExpr::Builtin(
                "int".into(),
            )))],
            is_variadic: true,
            is_noexcept: true,
        };
        for (raw_text, resolved, expected) in [
            (
                "volatile int * const",
                const_pointer,
                TypeExpr::Const(Box::new(TypeExpr::Pointer(Box::new(TypeExpr::Volatile(
                    Box::new(TypeExpr::Builtin("int".into())),
                ))))),
            ),
            (
                "int[3][8]",
                ResolvedType::Array {
                    element: Box::new(ResolvedType::Array {
                        element: Box::new(builtin.clone()),
                        size: Some(8),
                    }),
                    size: Some(3),
                },
                TypeExpr::Array {
                    element: Box::new(TypeExpr::Array {
                        element: Box::new(TypeExpr::Builtin("int".into())),
                        size: Some("8".into()),
                    }),
                    size: Some("3".into()),
                },
            ),
            (
                "int (*)(int &, ...) noexcept",
                ResolvedType::FunctionPointer(Box::new(function.clone())),
                TypeExpr::Pointer(Box::new(function_expr.clone())),
            ),
            (
                "int (&)(int &, ...) noexcept",
                ResolvedType::FunctionReference(Box::new(function)),
                TypeExpr::Reference(Box::new(function_expr)),
            ),
            (
                "::vehicle::Buffer<int>",
                ResolvedType::Template {
                    base: "::vehicle::Buffer".into(),
                    args: vec![ResolvedTemplateArgument::Type(builtin)],
                },
                TypeExpr::Template {
                    name: QualifiedTypeName {
                        segments: vec!["vehicle".into(), "Buffer".into()],
                        is_global: true,
                    },
                    arguments: vec![TypeArgument::Type(TypeExpr::Builtin("int".into()))],
                },
            ),
            (
                "Payload &&",
                ResolvedType::RValueReference(Box::new(ResolvedType::UserDefined(
                    "vehicle::Payload".into(),
                ))),
                TypeExpr::RValueReference(Box::new(TypeExpr::NamedType(QualifiedTypeName {
                    segments: vec!["vehicle".into(), "Payload".into()],
                    is_global: false,
                }))),
            ),
            (
                "T",
                ResolvedType::TemplateTypeParameter("T".into()),
                TypeExpr::NamedType(QualifiedTypeName {
                    segments: vec!["T".into()],
                    is_global: false,
                }),
            ),
            (
                "const T &",
                ResolvedType::Reference(Box::new(ResolvedType::Const(Box::new(
                    ResolvedType::TemplateTypeParameter("T".into()),
                )))),
                TypeExpr::Reference(Box::new(TypeExpr::Const(Box::new(TypeExpr::NamedType(
                    QualifiedTypeName {
                        segments: vec!["T".into()],
                        is_global: false,
                    },
                ))))),
            ),
            (
                "Buffer<T>",
                ResolvedType::Template {
                    base: "Buffer".into(),
                    args: vec![ResolvedTemplateArgument::Type(
                        ResolvedType::TemplateTypeParameter("T".into()),
                    )],
                },
                TypeExpr::Template {
                    name: QualifiedTypeName {
                        segments: vec!["Buffer".into()],
                        is_global: false,
                    },
                    arguments: vec![TypeArgument::Type(TypeExpr::NamedType(QualifiedTypeName {
                        segments: vec!["T".into()],
                        is_global: false,
                    }))],
                },
            ),
            (
                "Mixed<int, 3, float>",
                ResolvedType::Template {
                    base: "Mixed".into(),
                    args: vec![
                        ResolvedTemplateArgument::Type(ResolvedType::Builtin("int".into())),
                        ResolvedTemplateArgument::Value("3".into()),
                        ResolvedTemplateArgument::Type(ResolvedType::Builtin("float".into())),
                    ],
                },
                TypeExpr::Template {
                    name: QualifiedTypeName {
                        segments: vec!["Mixed".into()],
                        is_global: false,
                    },
                    arguments: vec![
                        TypeArgument::Type(TypeExpr::Builtin("int".into())),
                        TypeArgument::Value("3".into()),
                        TypeArgument::Type(TypeExpr::Builtin("float".into())),
                    ],
                },
            ),
        ] {
            assert_eq!(
                describe_type(raw_text.into(), &resolved),
                TypeDescription {
                    raw_text: raw_text.into(),
                    expression: Some(expected),
                },
            );
        }
    }

    #[test]
    fn unsupported_type_parts_preserve_only_raw_text() {
        for resolved in [
            ResolvedType::Unknown("Mixed<int, 3, float>".into()),
            ResolvedType::Dependent("T".into()),
            ResolvedType::Dependent("decltype(value)".into()),
            ResolvedType::Dependent("Missing".into()),
            ResolvedType::Pointer(Box::new(ResolvedType::Unknown("Missing".into()))),
            ResolvedType::Template {
                base: "Owner<double>::Mixed".into(),
                args: vec![ResolvedTemplateArgument::Type(ResolvedType::Builtin(
                    "int".into(),
                ))],
            },
            ResolvedType::Template {
                base: "Buffer".into(),
                args: vec![ResolvedTemplateArgument::Type(ResolvedType::Unknown(
                    "Missing".into(),
                ))],
            },
        ] {
            assert_eq!(
                describe_type("original type spelling".into(), &resolved),
                TypeDescription {
                    raw_text: "original type spelling".into(),
                    expression: None,
                },
            );
        }
    }
}
