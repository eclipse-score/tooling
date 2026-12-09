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

use crate::clang_adapter::scope::referenced_type_name;
use clang::{Entity, EntityKind};
use class_diagram::{FunctionArgument, TemplateParameter, TypeDescription};
use cpp_semantics::ResolvedType;

use crate::context::{CallableArgumentKey, CallableDeclarationKey, CallableOwnerKey};
use crate::types::resolver::{
    declared_argument_display_name, declared_type_display_name, resolve_declared_argument_type,
    resolve_declared_type, resolve_signature_type,
};
use crate::types::{
    describe_template_default, describe_template_default_with_references, describe_type,
};
use std::collections::{BTreeMap, HashMap};

/// Template defaults accumulated across callable redeclarations and translation units.
#[derive(Default)]
pub struct CallableTemplateDefaults {
    declarations: HashMap<CallableDeclarationKey, RetainedTemplateDeclaration>,
}

struct RetainedTemplateDeclaration {
    location: class_diagram::SourceLocation,
    arguments: Vec<FunctionArgument>,
    parameters: Option<Vec<TemplateParameter>>,
}

impl CallableTemplateDefaults {
    pub(crate) fn record(
        &mut self,
        identity: CallableDeclarationKey,
        location: class_diagram::SourceLocation,
        arguments: Vec<FunctionArgument>,
        parameters: Option<Vec<TemplateParameter>>,
    ) {
        if parameters.is_none() {
            return;
        }
        let existing =
            self.declarations
                .entry(identity)
                .or_insert_with(|| RetainedTemplateDeclaration {
                    location,
                    arguments,
                    parameters: parameters.clone(),
                });
        merge_template_defaults(&mut existing.parameters, parameters.as_deref());
    }

    /// Updates retained declarations without changing their spelling or source location.
    pub fn apply(
        &self,
        types: &mut BTreeMap<String, class_diagram::SimpleEntity>,
        free_functions: &mut [class_diagram::FreeFunctionDecl],
    ) {
        for (identity, retained) in &self.declarations {
            match &identity.owner {
                CallableOwnerKey::Method { class_id } => {
                    if let Some(method) = types.get_mut(class_id).and_then(|class| {
                        class.methods.iter_mut().find(|method| {
                            method.name == identity.signature.name
                                && method.template_parameters.is_some()
                                && method.source_location == retained.location
                                && method.parameters == retained.arguments
                                && method
                                    .modifiers
                                    .contains(&class_diagram::MethodModifier::Const)
                                    == identity.signature.is_const_method
                        })
                    }) {
                        merge_template_defaults(
                            &mut method.template_parameters,
                            retained.parameters.as_deref(),
                        );
                    }
                }
                CallableOwnerKey::FreeFunction {
                    enclosing_namespace_id,
                    ..
                } => {
                    if let Some(function) = free_functions.iter_mut().find(|function| {
                        function.name == identity.signature.name
                            && function.template_parameters.is_some()
                            && function.enclosing_namespace_id == *enclosing_namespace_id
                            && function.source_location == retained.location
                            && function.parameters == retained.arguments
                    }) {
                        merge_template_defaults(
                            &mut function.template_parameters,
                            retained.parameters.as_deref(),
                        );
                    }
                }
            }
        }
    }
}

fn merge_template_defaults(
    existing: &mut Option<Vec<TemplateParameter>>,
    incoming: Option<&[TemplateParameter]>,
) {
    let Some(incoming) = incoming else { return };
    match existing {
        None => *existing = Some(incoming.to_vec()),
        Some(existing) => merge_parameter_defaults(existing, incoming),
    }
}

fn merge_parameter_defaults(existing: &mut [TemplateParameter], incoming: &[TemplateParameter]) {
    if existing.len() != incoming.len() {
        return;
    }
    for (existing, incoming) in existing.iter_mut().zip(incoming) {
        match (existing, incoming) {
            (
                TemplateParameter::Type {
                    default_type,
                    is_pack,
                    ..
                },
                TemplateParameter::Type {
                    default_type: incoming_default,
                    is_pack: incoming_pack,
                    ..
                },
            ) if is_pack == incoming_pack && default_type.is_none() => {
                *default_type = incoming_default.clone();
            }
            (
                TemplateParameter::Template {
                    parameters,
                    is_pack,
                    ..
                },
                TemplateParameter::Template {
                    parameters: incoming_parameters,
                    is_pack: incoming_pack,
                    ..
                },
            ) if is_pack == incoming_pack => {
                merge_parameter_defaults(parameters, incoming_parameters)
            }
            _ => {}
        }
    }
}

/// Parameter data extracted once from a callable cursor.
///
/// `parameters`: display output.
/// `parameter_types`: semantic analysis.
/// `parameter_keys`: declaration deduplication.
pub(crate) struct ParsedCallableParameters {
    pub parameters: Vec<FunctionArgument>,
    pub parameter_types: Vec<ResolvedType>,
    pub parameter_keys: Vec<CallableArgumentKey>,
}

/// Returns callable parameters, including the fallback required for template cursors.
///
/// Normally libclang provides the parameter list via `Entity::get_arguments()`.
/// However, for some cursor kinds (e.g. `FunctionTemplate`) or certain libclang
/// versions, `get_arguments()` may return `None` even though the AST still
/// contains `ParmDecl` child cursors.
pub(crate) fn callable_arguments<'tu>(entity: &Entity<'tu>) -> Vec<Entity<'tu>> {
    // fall back to collecting all direct `ParmDecl` children from
    // the cursor to recover the parameter list.
    entity.get_arguments().unwrap_or_else(|| {
        entity
            .get_children()
            .into_iter()
            .filter(|child| child.get_kind() == EntityKind::ParmDecl)
            .collect()
    })
}

pub(crate) fn parse_callable_parameters(entity: &Entity) -> ParsedCallableParameters {
    let mut parameters = Vec::new();
    let mut parameter_types = Vec::new();
    let mut parameter_keys = Vec::new();

    for argument in callable_arguments(entity) {
        let argument_type = argument.get_type();
        let raw_param_type = argument_type
            .as_ref()
            .map(|ty| declared_argument_display_name(&argument, entity, ty))
            .unwrap_or_default();
        let resolved_type = argument_type
            .as_ref()
            .map(|ty| resolve_declared_argument_type(&argument, entity, ty));
        let signature_type = argument_type.as_ref().map(resolve_signature_type);
        let is_pack_expansion = raw_param_type.contains("...");

        parameters.push(FunctionArgument {
            name: argument.get_name().unwrap_or_default(),
            param_type: Some(match &resolved_type {
                Some(resolved) => {
                    describe_type(normalize_pack_expansion_type(&raw_param_type), resolved)
                }
                None => normalize_pack_expansion_type(&raw_param_type).into(),
            }),
            is_variadic: false,
            is_pack_expansion,
            direction: None,
            multiplicity: None,
        });

        if let Some(resolved_type) = resolved_type {
            parameter_types.push(resolved_type);
        }

        parameter_keys.push(CallableArgumentKey {
            param_type: signature_type
                .as_ref()
                .map(render_resolved_type_for_signature_identity),
            is_variadic: false,
            is_pack_expansion,
        });
    }

    if entity.get_type().is_some_and(|ty| ty.is_variadic()) {
        parameters.push(FunctionArgument {
            name: String::new(),
            param_type: None,
            is_variadic: true,
            is_pack_expansion: false,
            direction: None,
            multiplicity: None,
        });
        parameter_keys.push(CallableArgumentKey {
            param_type: None,
            is_variadic: true,
            is_pack_expansion: false,
        });
    }

    ParsedCallableParameters {
        parameters,
        parameter_types,
        parameter_keys,
    }
}

pub(crate) fn parse_callable_return_type(entity: &Entity) -> Option<TypeDescription> {
    entity.get_result_type().map(|return_type| {
        let resolved_type = resolve_declared_type(entity, &return_type);
        describe_type(
            declared_type_display_name(entity, &return_type),
            &resolved_type,
        )
    })
}

pub(crate) fn parse_template_parameters(entity: &Entity) -> Option<Vec<TemplateParameter>> {
    let parameters = entity
        .get_children()
        .into_iter()
        .filter_map(|child| match child.get_kind() {
            // template <typename Foo>  →  "name: Foo, is_pack: False"
            // Unnamed parameters retain an empty name, as in the design parser.
            // template <typename... Foo> -> "name: Foo, is_pack: True"
            EntityKind::TemplateTypeParameter => Some(TemplateParameter::Type {
                name: child.get_name().unwrap_or_default(),
                is_pack: is_template_parameter_pack(&child, entity),
                default_type: template_parameter_default_type(&child),
            }),
            // template <int N>  →  "name: N, value_type: int"
            EntityKind::NonTypeTemplateParameter => Some(TemplateParameter::NonType {
                name: child.get_name().unwrap_or_default(),
                value_type: child
                    .get_type()
                    .map(|ty| ty.get_display_name())
                    .unwrap_or_default(),
                is_pack: is_template_parameter_pack(&child, entity),
            }),
            // template <template<...> class C>  → "name: C, parameters: [...], is_pack: False"
            EntityKind::TemplateTemplateParameter => Some(TemplateParameter::Template {
                name: child.get_name().unwrap_or_default(),
                parameters: parse_template_parameters(&child).unwrap_or_default(),
                is_pack: is_template_parameter_pack(&child, entity),
            }),
            _ => None,
        })
        .collect::<Vec<_>>();

    (!parameters.is_empty()).then_some(parameters)
}

fn template_parameter_default_type(entity: &Entity) -> Option<TypeDescription> {
    let range = entity.get_range()?;
    let end = range.get_end().get_file_location();
    let mut after_equals = false;
    let mut type_tokens = Vec::new();
    let mut token_offsets = Vec::new();
    for token in range.tokenize() {
        if token.get_kind() == clang::token::TokenKind::Comment {
            continue;
        }
        let spelling = token.get_spelling();
        if !after_equals {
            after_equals = spelling == "=";
            continue;
        }
        let start = token.get_location().get_file_location();
        // Closing-angle tokens can cross the parameter cursor's exclusive end.
        if !spelling.is_empty()
            && spelling.bytes().all(|byte| byte == b'>')
            && start.file == end.file
            && start.offset + spelling.len() as u32 > end.offset
        {
            type_tokens.extend((start.offset..end.offset).map(|_| ">".to_string()));
        } else if start.file == end.file && start.offset < end.offset {
            token_offsets.push((type_tokens.len(), start.offset));
            type_tokens.push(spelling);
        }
    }
    if type_tokens.is_empty() {
        return None;
    }
    let mut references = HashMap::new();
    collect_default_references(entity, &token_offsets, &mut references);
    if references.is_empty() {
        return Some(describe_template_default(
            render_template_default_tokens(&type_tokens),
            &type_tokens,
        ));
    }
    Some(describe_template_default_with_references(
        render_template_default_tokens(&type_tokens),
        &type_tokens,
        &references,
    ))
}

fn collect_default_references(
    entity: &Entity,
    token_offsets: &[(usize, u32)],
    references: &mut HashMap<usize, String>,
) {
    for child in entity.get_children() {
        if matches!(
            child.get_kind(),
            EntityKind::TypeRef | EntityKind::TemplateRef
        ) {
            if let Some((location, name)) = child.get_location().zip(
                child
                    .get_reference()
                    .and_then(|decl| referenced_type_name(&decl)),
            ) {
                let location = location.get_file_location();
                if entity
                    .get_location()
                    .is_some_and(|origin| origin.get_file_location().file == location.file)
                {
                    if let Some((index, _)) = token_offsets
                        .iter()
                        .find(|(_, offset)| *offset == location.offset)
                    {
                        references.insert(*index, name);
                    }
                }
            }
        }
        collect_default_references(&child, token_offsets, references);
    }
}

fn render_template_default_tokens(type_tokens: &[String]) -> String {
    let mut spelling = String::new();
    let mut previous_is_comma = false;
    for token in type_tokens {
        let word_boundary = |character: char| character.is_alphanumeric() || character == '_';
        if previous_is_comma
            || (spelling.ends_with(word_boundary) && token.starts_with(word_boundary))
        {
            spelling.push(' ');
        }
        spelling.push_str(token);
        previous_is_comma = token == ",";
    }
    spelling
}

fn normalize_pack_expansion_type(param_type: &str) -> String {
    param_type.replace("...", "").trim().to_string()
}

fn render_resolved_type_for_signature_identity(resolved: &ResolvedType) -> String {
    let resolved = strip_top_level_cv_qualifiers_ref(resolved);
    match resolved {
        ResolvedType::Array { element, .. } => {
            ResolvedType::Pointer(element.clone()).render_for_display()
        }
        ResolvedType::Function { .. } => {
            ResolvedType::FunctionPointer(Box::new(resolved.clone())).render_for_display()
        }
        _ => resolved.render_for_display(),
    }
}

fn strip_top_level_cv_qualifiers_ref(resolved: &ResolvedType) -> &ResolvedType {
    match resolved {
        ResolvedType::Const(inner) | ResolvedType::Volatile(inner) => {
            strip_top_level_cv_qualifiers_ref(inner)
        }
        other => other,
    }
}

fn is_template_parameter_pack(entity: &Entity, parent: &Entity) -> bool {
    let Some(range) = entity.get_range() else {
        return false;
    };

    let tokens = range.tokenize();
    let mut depth = 0usize;
    for token in &tokens {
        if token.get_kind() == clang::token::TokenKind::Comment {
            continue;
        }
        let spelling = token.get_spelling();
        match spelling.as_str() {
            "=" if depth == 0 => break,
            "..." if depth == 0 => return true,
            "<" => depth += 1,
            _ if spelling.bytes().all(|byte| byte == b'>') => {
                depth = depth.saturating_sub(spelling.len());
            }
            _ => {}
        }
    }

    if tokens.is_empty()
        && entity
            .get_display_name()
            .as_deref()
            .is_some_and(|display_name| {
                display_name
                    .split('=')
                    .next()
                    .is_some_and(|declaration| declaration.contains("..."))
            })
    {
        return true;
    }

    if entity.get_name().is_some_and(|name| !name.is_empty()) {
        return false;
    }

    // libclang can end an unnamed parameter's extent before its ellipsis.
    // Inspect only the next non-comment token in the enclosing declaration,
    // never a later parameter or an ellipsis elsewhere in the class body.
    let end = range.get_end().get_file_location();
    parent.get_range().is_some_and(|parent_range| {
        parent_range
            .tokenize()
            .iter()
            .filter(|token| token.get_kind() != clang::token::TokenKind::Comment)
            .find(|token| {
                let location = token.get_location().get_file_location();
                location.file == end.file && location.offset >= end.offset
            })
            .is_some_and(|token| token.get_spelling() == "...")
    })
}

#[cfg(test)]
mod default_tests {
    use super::*;

    #[test]
    fn default_spelling_spaces_commas_without_changing_literals() {
        for (tokens, expected) in [
            (
                vec![
                    "enable_if_type_is_not_void",
                    "<",
                    "T",
                    ",",
                    "PointedType",
                    ">",
                ],
                "enable_if_type_is_not_void<T, PointedType>",
            ),
            (
                vec![
                    "std", "::", "map", "<", "K", ",", "std", "::", "map", "<", "K", ",", "V", ">",
                    ">",
                ],
                "std::map<K, std::map<K, V>>",
            ),
            (
                vec!["Container", "<", "T", ",", "\"a,b\"", ",", "','", ">"],
                "Container<T, \"a,b\", ','>",
            ),
            (vec!["unsigned", "long", "int"], "unsigned long int"),
        ] {
            let tokens = tokens.into_iter().map(String::from).collect::<Vec<_>>();
            assert_eq!(render_template_default_tokens(&tokens), expected);
        }
    }

    #[test]
    fn unsupported_defaults_retain_comma_spacing_without_an_expression() {
        for (tokens, expected) in [
            (
                vec!["Container", "<", "T", ",", "-", "1", ">"],
                "Container<T, -1>",
            ),
            (
                vec!["Container", "<", "T", ",", "sizeof", "(", "T", ")", ">"],
                "Container<T, sizeof(T)>",
            ),
        ] {
            let tokens = tokens.into_iter().map(String::from).collect::<Vec<_>>();
            let default =
                describe_template_default(render_template_default_tokens(&tokens), &tokens);
            assert_eq!(default.raw_text, expected);
            assert!(default.expression.is_none());
        }
    }

    fn parameter(name: &str, default: Option<&str>) -> TemplateParameter {
        TemplateParameter::Type {
            name: name.into(),
            is_pack: false,
            default_type: default.map(Into::into),
        }
    }

    #[test]
    fn defaults_fill_missing_positions_without_replacing_existing_declarations() {
        let mut existing = Some(vec![parameter("T", Some("int")), parameter("U", None)]);
        merge_template_defaults(
            &mut existing,
            Some(&[
                parameter("Renamed", Some("double")),
                parameter("Other", Some("float")),
            ]),
        );
        assert_eq!(
            existing,
            Some(vec![
                parameter("T", Some("int")),
                parameter("U", Some("float"))
            ])
        );
        merge_template_defaults(&mut existing, Some(&[parameter("T", Some("double"))]));
        assert_eq!(
            existing,
            Some(vec![
                parameter("T", Some("int")),
                parameter("U", Some("float"))
            ])
        );
    }

    #[test]
    fn nested_defaults_are_merged_without_crossing_parameter_kinds() {
        let mut existing = vec![TemplateParameter::Template {
            name: "Container".into(),
            is_pack: false,
            parameters: vec![parameter("T", None)],
        }];
        let mut incoming = existing.clone();
        if let TemplateParameter::Template { parameters, .. } = &mut incoming[0] {
            parameters[0] = parameter("U", Some("int"));
        }
        merge_parameter_defaults(&mut existing, &incoming);
        assert_eq!(
            existing,
            vec![TemplateParameter::Template {
                name: "Container".into(),
                is_pack: false,
                parameters: vec![parameter("T", Some("int"))],
            }]
        );
        let expected = existing.clone();
        merge_parameter_defaults(&mut existing, &[parameter("T", Some("double"))]);
        assert_eq!(existing, expected);
    }
}
