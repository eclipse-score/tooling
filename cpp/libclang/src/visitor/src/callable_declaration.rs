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

use clang::{Entity, EntityKind};
use class_diagram::{FunctionArgument, TemplateParameter, TypeDescription};
use cpp_semantics::ResolvedType;

use crate::context::CallableArgumentKey;
use crate::types::resolver::{
    declared_argument_display_name, declared_type_display_name, resolve_declared_argument_type,
    resolve_declared_type, resolve_signature_type,
};
use crate::types::{describe_template_default, describe_type};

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
            type_tokens.push(spelling);
        }
    }
    if type_tokens.is_empty() {
        return None;
    }
    let mut spelling = String::new();
    for token in &type_tokens {
        let word_boundary = |character: char| character.is_alphanumeric() || character == '_';
        if spelling.ends_with(word_boundary) && token.starts_with(word_boundary) {
            spelling.push(' ');
        }
        spelling.push_str(token);
    }
    Some(describe_template_default(spelling, &type_tokens))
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
