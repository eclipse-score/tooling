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

use serde::{Deserialize, Serialize};

pub type EntityId = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ResolvedTemplateArgument {
    Type(ResolvedType),
    Value(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ResolvedNameSegment {
    Identifier(String),
    Template {
        name: String,
        args: Vec<ResolvedTemplateArgument>,
    },
}

impl ResolvedNameSegment {
    fn arguments(&self) -> &[ResolvedTemplateArgument] {
        match self {
            Self::Identifier(_) => &[],
            Self::Template { args, .. } => args,
        }
    }

    fn render(&self) -> String {
        match self {
            Self::Identifier(name) => name.clone(),
            Self::Template { name, args } => render_template(name, args),
        }
    }
}

/// Language-level representation of a C++ type after libclang extraction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ResolvedType {
    Builtin(String),
    UserDefined(EntityId),
    /// Declared alias identity with a target for semantic analysis.
    Alias {
        name: Vec<ResolvedNameSegment>,
        target: Box<ResolvedType>,
    },
    TemplateTypeParameter(String),
    Template {
        base: EntityId,
        args: Vec<ResolvedTemplateArgument>,
    },
    Qualified {
        declaration_id: EntityId,
        segments: Vec<ResolvedNameSegment>,
    },
    Function {
        return_type: Box<ResolvedType>,
        parameter_types: Vec<ResolvedType>,
        is_variadic: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        is_noexcept: bool,
    },
    FunctionPointer(Box<ResolvedType>),
    FunctionReference(Box<ResolvedType>),
    Pointer(Box<ResolvedType>),
    Reference(Box<ResolvedType>),
    RValueReference(Box<ResolvedType>),
    Const(Box<ResolvedType>),
    Volatile(Box<ResolvedType>),
    Array {
        element: Box<ResolvedType>,
        size: Option<usize>,
    },
    Unknown(String),
    /// A type that is structurally unresolvable without template instantiation,
    /// e.g. `decltype(some_trait_impl(std::declval<T>()))` inside an
    /// uninstantiated template (the common SFINAE/trait-detection idiom). This is
    /// distinct from `Unknown`: it is an expected, permanent limitation of
    /// AST-only analysis rather than a gap in the resolver, so callers should not
    /// treat it as an error condition.
    Dependent(String),
}

impl ResolvedType {
    /// Returns whether this type should be treated as non-owning for relationship inference.
    ///
    /// Notes:
    /// - Pointer/reference/function-pointer wrappers are always non-owning.
    /// - Qualifiers and containers recurse into the wrapped/contained type.
    /// - A few standard wrappers are modeled as non-owning by policy.
    pub fn is_non_owning(&self) -> bool {
        match self {
            Self::Pointer(_)
            | Self::Reference(_)
            | Self::RValueReference(_)
            | Self::FunctionPointer(_)
            | Self::FunctionReference(_) => true,
            Self::Alias { target: inner, .. } | Self::Const(inner) | Self::Volatile(inner) => {
                inner.is_non_owning()
            }
            Self::Function {
                return_type,
                parameter_types,
                ..
            } => {
                return_type.is_non_owning()
                    || parameter_types.iter().any(ResolvedType::is_non_owning)
            }
            Self::Array { element, .. } => element.is_non_owning(),
            Self::Qualified { segments, .. } => segments.last().is_some_and(|segment| {
                segment.arguments().iter().any(|argument| match argument {
                    ResolvedTemplateArgument::Type(ty) => ty.is_non_owning(),
                    ResolvedTemplateArgument::Value(_) => false,
                })
            }),
            Self::Template { base, args } => {
                matches!(
                    base.trim_start_matches("::"),
                    "std::weak_ptr"
                        | "std::shared_ptr"
                        | "std::reference_wrapper"
                        | "std::observer_ptr"
                ) || args.iter().any(|argument| match argument {
                    ResolvedTemplateArgument::Type(ty) => ty.is_non_owning(),
                    ResolvedTemplateArgument::Value(_) => false,
                })
            }
            _ => false,
        }
    }

    /// Extracts a candidate relationship target entity id from a resolved type tree.
    ///
    /// Traversal policy:
    /// - Template prefers first resolvable argument, then falls back to template base.
    ///   This intentionally keeps relationship targets at the template-family
    ///   level for now, even when the model also contains partial-specialization
    ///   entities with more specific ids.
    /// - Function prefers return type, then parameter types.
    /// - Wrapper/qualifier/array nodes delegate to their inner element.
    pub fn relationship_target_entity_id(&self) -> Option<&str> {
        match self {
            Self::Builtin(_)
            | Self::TemplateTypeParameter(_)
            | Self::Unknown(_)
            | Self::Dependent(_) => None,
            Self::UserDefined(id) => Some(id),
            Self::Qualified {
                declaration_id,
                segments,
            } => segments
                .last()
                .and_then(|segment| {
                    segment
                        .arguments()
                        .iter()
                        .find_map(|argument| match argument {
                            ResolvedTemplateArgument::Type(ty) => {
                                ty.relationship_target_entity_id()
                            }
                            ResolvedTemplateArgument::Value(_) => None,
                        })
                })
                .or(Some(declaration_id)),
            Self::Template { base, args } => args
                .iter()
                .find_map(|argument| match argument {
                    ResolvedTemplateArgument::Type(ty) => ty.relationship_target_entity_id(),
                    ResolvedTemplateArgument::Value(_) => None,
                })
                .or(Some(base)),
            Self::Function {
                return_type,
                parameter_types,
                ..
            } => return_type.relationship_target_entity_id().or_else(|| {
                parameter_types
                    .iter()
                    .find_map(ResolvedType::relationship_target_entity_id)
            }),
            Self::Alias { target: inner, .. }
            | Self::FunctionPointer(inner)
            | Self::FunctionReference(inner)
            | Self::Pointer(inner)
            | Self::Reference(inner)
            | Self::RValueReference(inner)
            | Self::Const(inner)
            | Self::Volatile(inner) => inner.relationship_target_entity_id(),
            Self::Array { element, .. } => element.relationship_target_entity_id(),
        }
    }

    /// Returns a direct referenced entity id for base-type style lookups.
    ///
    /// Unlike `relationship_target_entity_id`, this intentionally keeps template-base
    /// semantics for inheritance resolution and does not attempt to target a
    /// particular partial specialization entity.
    pub fn referenced_entity_id(&self) -> Option<&str> {
        match self.referenced_entity_root() {
            Self::UserDefined(id) => Some(id),
            Self::Template { base, .. } => Some(base),
            Self::Qualified { declaration_id, .. } => Some(declaration_id),
            _ => None,
        }
    }

    /// Unwraps qualifiers/wrappers to the core entity-bearing node.
    ///
    /// This helper is used by `referenced_entity_id` so that ownership/indirection
    /// wrappers do not affect base-type lookup.
    fn referenced_entity_root(&self) -> &ResolvedType {
        match self {
            Self::Alias { target: inner, .. }
            | Self::FunctionPointer(inner)
            | Self::FunctionReference(inner)
            | Self::Pointer(inner)
            | Self::Reference(inner)
            | Self::RValueReference(inner)
            | Self::Const(inner)
            | Self::Volatile(inner) => inner.referenced_entity_root(),
            Self::Array { element, .. } => element.referenced_entity_root(),
            _ => self,
        }
    }

    pub fn render_for_display(&self) -> String {
        normalize_pointer_reference_spacing(self.render())
    }

    fn render(&self) -> String {
        match self {
            // Semantic rendering uses targets; declared type expressions use alias names.
            Self::Alias { target, .. } => target.render(),
            Self::Builtin(name)
            | Self::UserDefined(name)
            | Self::TemplateTypeParameter(name)
            | Self::Unknown(name)
            | Self::Dependent(name) => name.clone(),
            Self::Template { base, args } => render_template(base, args),
            Self::Qualified { segments, .. } => segments
                .iter()
                .map(ResolvedNameSegment::render)
                .collect::<Vec<_>>()
                .join("::"),
            Self::Function {
                return_type,
                parameter_types,
                is_variadic,
                is_noexcept,
            } => {
                let mut parameters = parameter_types.iter().map(Self::render).collect::<Vec<_>>();
                if *is_variadic {
                    parameters.push("...".to_string());
                }
                let noexcept = if *is_noexcept { " noexcept" } else { "" };
                format!(
                    "{}({}){noexcept}",
                    return_type.render(),
                    parameters.join(", ")
                )
            }
            Self::FunctionPointer(inner) => render_function_wrapper(inner, "*"),
            Self::FunctionReference(inner) => render_function_wrapper(inner, "&"),
            Self::Pointer(inner) => render_function_wrapper(inner, "*"),
            Self::Reference(inner) => render_function_wrapper(inner, "&"),
            Self::RValueReference(inner) => render_function_wrapper(inner, "&&"),
            Self::Const(inner) => render_qualified_type(inner, true, false),
            Self::Volatile(inner) => render_qualified_type(inner, false, true),
            Self::Array { .. } => render_qualified_type(self, false, false),
        }
    }
}

fn render_qualified_type(
    mut inner: &ResolvedType,
    mut is_const: bool,
    mut is_volatile: bool,
) -> String {
    let mut dimensions = String::new();
    loop {
        match inner {
            ResolvedType::Alias { target, .. } => inner = target,
            ResolvedType::Const(target) => {
                is_const = true;
                inner = target;
            }
            ResolvedType::Volatile(target) => {
                is_volatile = true;
                inner = target;
            }
            ResolvedType::Array { element, size } => {
                match size {
                    Some(size) => dimensions.push_str(&format!("[{size}]")),
                    None => dimensions.push_str("[]"),
                }
                inner = element;
            }
            _ => break,
        }
    }

    let qualifiers = match (is_const, is_volatile) {
        (true, true) => "const volatile",
        (true, false) => "const",
        (false, true) => "volatile",
        (false, false) => return format!("{}{dimensions}", inner.render()),
    };
    let rendered = match inner {
        ResolvedType::Pointer(pointee) | ResolvedType::FunctionPointer(pointee) => {
            render_function_wrapper(pointee, &format!("*{qualifiers}"))
        }
        _ => format!("{qualifiers} {}", inner.render()),
    };
    format!("{rendered}{dimensions}")
}

fn render_template(name: &str, args: &[ResolvedTemplateArgument]) -> String {
    format!(
        "{name}<{}>",
        args.iter()
            .map(|argument| match argument {
                ResolvedTemplateArgument::Type(ty) => ty.render(),
                ResolvedTemplateArgument::Value(value) => value.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn render_function_wrapper(inner: &ResolvedType, marker: &str) -> String {
    if let ResolvedType::Alias { target, .. } = inner {
        return render_function_wrapper(target, marker);
    }

    if let ResolvedType::Function {
        return_type,
        parameter_types,
        is_variadic,
        is_noexcept,
    } = inner
    {
        let mut parameters = parameter_types
            .iter()
            .map(ResolvedType::render)
            .collect::<Vec<_>>();
        if *is_variadic {
            parameters.push("...".to_string());
        }
        let noexcept = if *is_noexcept { " noexcept" } else { "" };
        format!(
            "{} ({marker})({}){noexcept}",
            return_type.render(),
            parameters.join(", ")
        )
    } else {
        format!("{}{marker}", inner.render())
    }
}

/// Normalizes spacing before pointer and reference markers for display.
///
/// Rules:
/// - Insert one space before the first marker in a consecutive `*` or `&` sequence.
/// - Keep subsequent markers adjacent, preserving `**` and `&&`.
/// - Preserve function pointer/reference markers in `(*)` and `(&)`, whose
///   parentheses already provide separation.
///
/// Examples:
//     `Type*`  -> `Type *`
//     `Type**` -> `Type **`
///    `Type&&` -> `Type &&`
///    `void(*)(T)` -> `void (*)(T)`
fn normalize_pointer_reference_spacing(type_name: String) -> String {
    let chars: Vec<char> = type_name.chars().collect();
    let mut output = String::with_capacity(type_name.len() + 8);

    for (index, character) in chars.iter().copied().enumerate() {
        if is_pointer_or_reference(character) && !is_function_pointer_marker(&chars, index) {
            insert_space_before_pointer_marker(&mut output, &chars, index);
        }
        output.push(character);
    }

    output
}

fn is_pointer_or_reference(character: char) -> bool {
    matches!(character, '*' | '&')
}

fn is_function_pointer_marker(characters: &[char], index: usize) -> bool {
    matches!(characters.get(index), Some('*' | '&'))
        && matches!(
            (
                index.checked_sub(1).and_then(|i| characters.get(i)),
                characters.get(index + 1)
            ),
            (Some('('), Some(')'))
        )
}

/// Adds a separator before the first marker unless one is already present.
fn insert_space_before_pointer_marker(output: &mut String, characters: &[char], index: usize) {
    let previous_input = index
        .checked_sub(1)
        .and_then(|i| characters.get(i))
        .copied();

    let is_first_marker = !matches!(previous_input, Some('*' | '&'));
    if is_first_marker && !output.ends_with(' ') && !output.ends_with('(') {
        output.push(' ');
    }
}

#[cfg(test)]
mod tests {
    use super::{ResolvedNameSegment, ResolvedTemplateArgument, ResolvedType};

    #[test]
    fn qualified_types_preserve_arguments_and_declaration_identity() {
        let ty = ResolvedType::Qualified {
            declaration_id: "demo::Owner::Inner::Leaf".into(),
            segments: vec![
                ResolvedNameSegment::Identifier("demo".into()),
                ResolvedNameSegment::Template {
                    name: "Owner".into(),
                    args: vec![ResolvedTemplateArgument::Type(ResolvedType::Pointer(
                        Box::new(ResolvedType::Builtin("double".into())),
                    ))],
                },
                ResolvedNameSegment::Template {
                    name: "Inner".into(),
                    args: vec![ResolvedTemplateArgument::Type(ResolvedType::Builtin(
                        "int".into(),
                    ))],
                },
                ResolvedNameSegment::Identifier("Leaf".into()),
            ],
        };
        assert_eq!(
            ty.render_for_display(),
            "demo::Owner<double *>::Inner<int>::Leaf"
        );
        assert_eq!(ty.referenced_entity_id(), Some("demo::Owner::Inner::Leaf"));
        assert_eq!(
            ty.relationship_target_entity_id(),
            Some("demo::Owner::Inner::Leaf")
        );
        assert!(!ty.is_non_owning());
    }

    #[test]
    fn aliases_preserve_target_relationships() {
        for target in [
            ResolvedType::UserDefined("a::Payload".into()),
            ResolvedType::Pointer(Box::new(ResolvedType::UserDefined("a::Payload".into()))),
            ResolvedType::Template {
                base: "std::vector".into(),
                args: vec![ResolvedTemplateArgument::Type(ResolvedType::UserDefined(
                    "a::Payload".into(),
                ))],
            },
        ] {
            let alias = ResolvedType::Alias {
                name: vec![
                    ResolvedNameSegment::Identifier("a".into()),
                    ResolvedNameSegment::Identifier("Alias".into()),
                ],
                target: Box::new(target.clone()),
            };
            assert_eq!(alias.relationship_target_entity_id(), Some("a::Payload"));
            assert_eq!(alias.referenced_entity_id(), target.referenced_entity_id());
            assert_eq!(alias.is_non_owning(), target.is_non_owning());
            assert_eq!(alias.render_for_display(), target.render_for_display());
        }
    }

    #[test]
    fn resolves_referenced_entities_through_wrappers() {
        let wrapped = ResolvedType::Const(Box::new(ResolvedType::Pointer(Box::new(
            ResolvedType::UserDefined("Vehicle::Engine".to_string()),
        ))));
        assert_eq!(wrapped.referenced_entity_id(), Some("Vehicle::Engine"));

        let function_pointer =
            ResolvedType::FunctionPointer(Box::new(ResolvedType::Const(Box::new(
                ResolvedType::Pointer(Box::new(ResolvedType::UserDefined("Engine".to_string()))),
            ))));
        assert_eq!(function_pointer.referenced_entity_id(), Some("Engine"));

        let template = ResolvedType::Reference(Box::new(ResolvedType::Template {
            base: "std::vector".to_string(),
            args: vec![ResolvedTemplateArgument::Type(ResolvedType::UserDefined(
                "Vehicle::Engine".to_string(),
            ))],
        }));
        assert_eq!(template.referenced_entity_id(), Some("std::vector"));
    }

    #[test]
    fn relationship_target_prefers_template_argument() {
        let ty = ResolvedType::Template {
            base: "std::vector".to_string(),
            args: vec![
                ResolvedTemplateArgument::Value("3".into()),
                ResolvedTemplateArgument::Type(ResolvedType::UserDefined("Vehicle::Engine".into())),
            ],
        };
        assert_eq!(ty.relationship_target_entity_id(), Some("Vehicle::Engine"));

        let value_only = ResolvedType::Template {
            base: "Buffer".into(),
            args: vec![ResolvedTemplateArgument::Value("8".into())],
        };
        assert_eq!(value_only.relationship_target_entity_id(), Some("Buffer"));
        assert!(!value_only.is_non_owning());
    }

    #[test]
    fn renders_composite_types() {
        let pointer = ResolvedType::Pointer(Box::new(ResolvedType::UserDefined(
            "MyNamespace::Engine".to_string(),
        )));
        assert_eq!(pointer.render_for_display(), "MyNamespace::Engine *");

        let array = ResolvedType::Array {
            element: Box::new(ResolvedType::Builtin("int".to_string())),
            size: Some(8),
        };
        assert_eq!(array.render_for_display(), "int[8]");

        let multidimensional_array = ResolvedType::Array {
            element: Box::new(array),
            size: Some(2),
        };
        assert_eq!(multidimensional_array.render_for_display(), "int[2][8]");

        let mixed = ResolvedType::Template {
            base: "Mixed".into(),
            args: vec![
                ResolvedTemplateArgument::Type(ResolvedType::Builtin("int".into())),
                ResolvedTemplateArgument::Value("3".into()),
                ResolvedTemplateArgument::Type(ResolvedType::Builtin("float".into())),
            ],
        };
        assert_eq!(mixed.render_for_display(), "Mixed<int, 3, float>");
    }

    #[test]
    fn renders_alias_qualifiers_on_the_expanded_target_once() {
        let pointer = ResolvedType::Pointer(Box::new(ResolvedType::Builtin("int".into())));
        for (target, expected) in [
            (pointer.clone(), "int *const"),
            (ResolvedType::Const(Box::new(pointer.clone())), "int *const"),
            (
                ResolvedType::Volatile(Box::new(pointer)),
                "int *const volatile",
            ),
            (
                ResolvedType::Pointer(Box::new(ResolvedType::Const(Box::new(
                    ResolvedType::Builtin("int".into()),
                )))),
                "const int *const",
            ),
        ] {
            let alias = ResolvedType::Alias {
                name: vec![ResolvedNameSegment::Identifier("Ptr".into())],
                target: Box::new(target),
            };
            assert_eq!(
                ResolvedType::Const(Box::new(alias)).render_for_display(),
                expected
            );
        }
    }

    #[test]
    fn renders_function_alias_declarators() {
        let callback = ResolvedType::Alias {
            name: vec![ResolvedNameSegment::Identifier("Callback".into())],
            target: Box::new(ResolvedType::Alias {
                name: vec![ResolvedNameSegment::Identifier("Signature".into())],
                target: Box::new(ResolvedType::Function {
                    return_type: Box::new(ResolvedType::Builtin("void".into())),
                    parameter_types: vec![ResolvedType::Builtin("int".into())],
                    is_variadic: true,
                    is_noexcept: true,
                }),
            }),
        };
        for (ty, expected) in [
            (
                ResolvedType::Pointer(Box::new(callback.clone())),
                "void (*)(int, ...) noexcept",
            ),
            (
                ResolvedType::Reference(Box::new(callback.clone())),
                "void (&)(int, ...) noexcept",
            ),
            (
                ResolvedType::RValueReference(Box::new(callback.clone())),
                "void (&&)(int, ...) noexcept",
            ),
            (
                ResolvedType::Const(Box::new(ResolvedType::Pointer(Box::new(callback)))),
                "void (*const)(int, ...) noexcept",
            ),
        ] {
            assert_eq!(ty.render_for_display(), expected);
        }
    }

    #[test]
    fn renders_qualified_and_callable_types() {
        let const_pointer = ResolvedType::Const(Box::new(ResolvedType::Pointer(Box::new(
            ResolvedType::Builtin("int".to_string()),
        ))));
        assert_eq!(const_pointer.render_for_display(), "int *const");

        let function = ResolvedType::Function {
            return_type: Box::new(ResolvedType::Builtin("void".to_string())),
            parameter_types: vec![ResolvedType::UserDefined("Engine".to_string())],
            is_variadic: false,
            is_noexcept: false,
        };
        assert_eq!(
            ResolvedType::FunctionPointer(Box::new(function)).render_for_display(),
            "void (*)(Engine)"
        );
    }

    #[test]
    fn identifies_non_owning_and_dependent_types() {
        let shared_ptr = ResolvedType::Template {
            base: "std::shared_ptr".to_string(),
            args: vec![ResolvedTemplateArgument::Type(ResolvedType::UserDefined(
                "Engine".to_string(),
            ))],
        };
        assert!(shared_ptr.is_non_owning());

        let dependent = ResolvedType::Dependent("decltype(foo(std::declval<T>()))".to_string());
        assert_eq!(dependent.referenced_entity_id(), None);
        assert_eq!(dependent.relationship_target_entity_id(), None);
        assert!(!dependent.is_non_owning());
        assert_eq!(
            dependent.render_for_display(),
            "decltype(foo(std::declval<T>()))"
        );

        let parameter = ResolvedType::TemplateTypeParameter("T".into());
        assert_eq!(parameter.referenced_entity_id(), None);
        assert_eq!(parameter.relationship_target_entity_id(), None);
        assert!(!parameter.is_non_owning());
        assert_eq!(parameter.render_for_display(), "T");
    }
}
