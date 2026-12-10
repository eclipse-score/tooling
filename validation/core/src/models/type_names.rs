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

//! C++ type spellings and method identities used by model indexing and validation.

use class_diagram::{FunctionArgument, Method, MethodModifier, TemplateParameter, TypeDescription};
use source_location::SourceLocation;

pub(crate) fn method_key(method: &Method) -> String {
    let parameter_types = parameter_signature(&method.parameters);
    let const_qualifier = if method.modifiers.contains(&MethodModifier::Const) {
        " const"
    } else {
        ""
    };
    format!("{}({}){}", method.name, parameter_types, const_qualifier)
}

pub(crate) fn parameter_signature(parameters: &[FunctionArgument]) -> String {
    parameters
        .iter()
        .map(|parameter| {
            let variadic = if parameter.is_variadic || parameter.is_pack_expansion {
                "..."
            } else {
                ""
            };
            format!(
                "{}{}",
                parameter
                    .param_type
                    .as_ref()
                    .map(|ty| render_type_name(&ty.raw_text))
                    .unwrap_or_default(),
                variadic
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn contains_literal(type_name: &str) -> bool {
    type_name.contains('"') || type_name.contains('\'')
}

pub(crate) fn render_type_name(type_name: &str) -> String {
    if contains_literal(type_name) {
        type_name.to_string()
    } else {
        normalize_type_name(type_name)
    }
}

pub(crate) fn normalized_method(method: &Method) -> Method {
    let mut normalized = method.clone();
    normalized.source_location = SourceLocation::new("", 0);
    if normalized.is_conversion {
        if let Some(return_type) = &normalized.return_type {
            normalized.name = format!("operator {}", render_type_name(&return_type.raw_text));
        }
    }
    normalize_callable_types(
        &mut normalized.return_type,
        &mut normalized.parameters,
        &mut normalized.template_parameters,
    );
    normalized
}

pub(crate) fn normalize_callable_types(
    return_type: &mut Option<TypeDescription>,
    parameters: &mut [FunctionArgument],
    template_parameters: &mut Option<Vec<TemplateParameter>>,
) {
    if let Some(ty) = return_type {
        ty.raw_text = render_type_name(&ty.raw_text);
    }
    for parameter in parameters {
        if let Some(ty) = &mut parameter.param_type {
            ty.raw_text = render_type_name(&ty.raw_text);
        }
    }
    if let Some(parameters) = template_parameters {
        normalize_template_declarations(parameters);
    }
}

pub(crate) fn normalize_template_declarations(parameters: &mut [TemplateParameter]) {
    for parameter in parameters {
        match parameter {
            TemplateParameter::NonType { value_type, .. } => {
                *value_type = normalize_non_type_template_parameter_type(value_type);
            }
            TemplateParameter::Template { parameters, .. } => {
                normalize_template_declarations(parameters);
            }
            TemplateParameter::Type { default_type, .. } => {
                *default_type = default_type
                    .as_ref()
                    .map(|ty| render_type_name(&ty.raw_text).into());
            }
        }
    }
}

pub(crate) fn normalize_parameter_type(type_name: &str) -> String {
    strip_top_level_const(&normalize_type_name(type_name))
}

// Top-level const on a by-value parameter is not part of the C++ signature.
fn strip_top_level_const(type_name: &str) -> String {
    if let Some(pointer) = type_name.strip_suffix("*const") {
        return format!("{pointer}*");
    }
    match type_name.strip_prefix("const") {
        Some(rest) if rest.starts_with(char::is_whitespace) && !has_top_level_declarator(rest) => {
            rest.trim_start().to_string()
        }
        _ => type_name.to_string(),
    }
}

// A `*`, `&`, `[` or `(` outside template arguments makes a leading const low-level.
fn has_top_level_declarator(type_name: &str) -> bool {
    let mut depth = 0usize;
    type_name.chars().any(|character| match character {
        '<' => {
            depth += 1;
            false
        }
        '>' => {
            depth = depth.saturating_sub(1);
            false
        }
        '*' | '&' | '[' | '(' => depth == 0,
        _ => false,
    })
}

// `T* const` and `T *const` both become `T*const`.
fn tighten_pointer_const(type_name: &str) -> String {
    let mut tightened = String::with_capacity(type_name.len());
    let mut rest = type_name;
    while let Some(star) = rest.find('*') {
        tightened.push_str(&rest[..=star]);
        rest = &rest[star + 1..];
        let trimmed = rest.trim_start();
        let is_const_keyword = trimmed.strip_prefix("const").is_some_and(|tail| {
            !tail.starts_with(|character: char| character.is_alphanumeric() || character == '_')
        });
        if is_const_keyword {
            rest = trimmed;
        }
    }
    tightened.push_str(rest);
    tightened
}

pub(crate) fn normalize_non_type_template_parameter_type(type_name: &str) -> String {
    // Preserve existing behavior for potentially literal-bearing expressions.
    // Whitespace within literals is significant and must not be collapsed.
    if contains_literal(type_name) {
        return type_name.to_string();
    }

    normalize_type_name(&type_name.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub(crate) fn normalize_type_name(type_name: &str) -> String {
    if contains_literal(type_name) {
        return type_name.to_string();
    }
    normalize_qualified_name(&normalize_type_spelling(type_name))
}

/// Type spelling without the namespace separator rewrite, which would turn
/// the `.` of a value like `1.5` or `cfg.timeout` into `::`.
pub(crate) fn normalize_type_spelling(type_name: &str) -> String {
    let type_name = normalize_scope_spacing(type_name.trim());
    let spelling = normalize_std_namespace(type_name.trim_start_matches("::"));
    tighten_pointer_const(&spelling.replace(" *", "*").replace(" &", "&"))
}

fn normalize_std_namespace(type_name: &str) -> String {
    let mut spelling = String::with_capacity(type_name.len());
    let mut start = 0;
    for (index, _) in type_name.match_indices("std::") {
        let prefix = &type_name[..index];
        if prefix
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
        {
            continue;
        }
        let end = if let Some(parent) = prefix.strip_suffix("::") {
            if has_scope_parent(parent) {
                continue;
            }
            index - 2
        } else {
            index
        };
        spelling.push_str(&type_name[start..end]);
        start = index + "std::".len();
    }
    spelling.push_str(&type_name[start..]);
    spelling
}

fn normalize_scope_spacing(type_name: &str) -> String {
    let mut result = String::with_capacity(type_name.len());
    let mut start = 0;
    for (index, _) in type_name.match_indices("::") {
        let before = &type_name[start..index];
        if has_scope_parent(before) {
            result.push_str(before.trim_end());
        } else {
            result.push_str(before);
        }
        result.push_str("::");
        let after = &type_name[index + 2..];
        start = type_name.len() - after.trim_start().len();
    }
    result.push_str(&type_name[start..]);
    result
}

fn has_scope_parent(prefix: &str) -> bool {
    let prefix = prefix.trim_end();
    let Some(last) = prefix.chars().next_back() else {
        return false;
    };
    if matches!(last, '>' | ')' | ']') {
        return true;
    }
    if !last.is_alphanumeric() && last != '_' {
        return false;
    }
    let name = prefix
        .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
        .next();
    !matches!(
        name,
        Some("const" | "volatile" | "class" | "struct" | "typename")
    )
}

pub(crate) fn normalize_qualified_name(reference: &str) -> String {
    // TODO: Remove this workaround once class diagram and implementation parser UIDs use the same namespace separator.
    reference.trim().replace('.', "::")
}

/// Qualified name of a type without cv-qualifiers, `class`/`struct` keywords,
/// pointers and references: `const ns::T *const &` becomes `ns::T`.
pub(crate) fn base_type_name(type_name: &str) -> String {
    let normalized = normalize_type_name(type_name);
    let mut name = normalized.trim();
    loop {
        let stripped = ["const", "volatile", "class", "struct"]
            .iter()
            .find_map(|keyword| strip_leading_keyword(name, keyword))
            .or_else(|| strip_trailing_declarator(name));
        match stripped {
            Some(rest) => name = rest.trim(),
            None => return name.trim_start_matches("::").to_string(),
        }
    }
}

fn strip_leading_keyword<'a>(name: &'a str, keyword: &str) -> Option<&'a str> {
    name.strip_prefix(keyword)
        .filter(|rest| rest.starts_with(char::is_whitespace))
}

fn strip_trailing_declarator(name: &str) -> Option<&str> {
    if let Some(rest) = name.strip_suffix(['&', '*']) {
        return Some(rest);
    }
    ["const", "volatile"].iter().find_map(|keyword| {
        name.strip_suffix(keyword)
            .filter(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_type_spelling_preserves_nested_std_qualifiers() {
        for (written, expected) in [
            ("std::string", "string"),
            ("::std::string", "string"),
            ("std :: string", "string"),
            ("ns::std::Callback", "ns::std::Callback"),
            ("ns :: std :: Callback", "ns::std::Callback"),
            ("::ns::std::Callback", "ns::std::Callback"),
            ("mystd::Callback", "mystd::Callback"),
            ("my_std::Callback", "my_std::Callback"),
            ("Map<std::string>", "Map<string>"),
            ("Map<::std::string>", "Map<string>"),
            ("Map<ns :: std::Callback>", "Map<ns::std::Callback>"),
            (
                "Pair<std::string, ns::std::Callback>",
                "Pair<string, ns::std::Callback>",
            ),
            ("Map<A>::std::Callback", "Map<A>::std::Callback"),
            ("const ::std::string &", "const string&"),
        ] {
            assert_eq!(normalize_type_spelling(written), expected, "{written}");
        }
        assert_ne!(
            normalize_type_name("ns::std::Callback"),
            normalize_type_name("ns::Callback")
        );
        for literal in [
            "Config<\"ns :: std\">",
            "Config<' '>",
            "Config<\"ns.value\">",
        ] {
            assert_eq!(normalize_type_name(literal), literal);
            assert_eq!(render_type_name(literal), literal);
        }
    }

    #[test]
    fn namespace_normalization_preserves_identifier_boundaries() {
        for (design, implementation, expected) in [
            ("std::string", "string", true),
            ("mystd::X", "myX", false),
            ("my_std::X", "my_X", false),
            ("ns::std::X", "ns::X", false),
            ("Box<mystd::X>", "Box<myX>", false),
        ] {
            assert_eq!(
                normalize_type_name(design) == normalize_type_name(implementation),
                expected,
                "{design} vs {implementation}"
            );
        }
    }

    #[test]
    fn base_type_name_removes_qualifiers_and_declarators() {
        for (written, expected) in [
            ("Callback", "Callback"),
            ("const Callback&", "Callback"),
            ("Callback const&", "Callback"),
            ("Callback *const", "Callback"),
            ("Callback* const", "Callback"),
            ("const  volatile Callback &&", "Callback"),
            ("struct ns::Callback*", "ns::Callback"),
            ("::ns.Callback", "ns::Callback"),
            ("std::Callback", "Callback"),
            ("::std::string", "string"),
            ("Map<std::string, std::Callback>", "Map<string, Callback>"),
            ("ns::std::Callback", "ns::std::Callback"),
            ("mystd::Callback", "mystd::Callback"),
            ("my_std::Callback", "my_std::Callback"),
            ("_std::Callback", "_std::Callback"),
            ("2std::Callback", "2std::Callback"),
            ("Callback<int>", "Callback<int>"),
            ("constant", "constant"),
        ] {
            assert_eq!(base_type_name(written), expected, "{written}");
        }
    }
}
