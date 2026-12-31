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

//! Validation: messages between an actor and the SEooC are checked against
//! the public API. External systems and gates are not checked.
//!
//! With a component diagram, a call is checked against the public interfaces
//! the element provides (actor call) or requires (callback). An element that
//! binds no public interface, or a missing component diagram, falls back to
//! the whole public API by name. Callback values may also be named by their
//! public API parameter or by an earlier registration in the same diagram.

use crate::Finding;
use std::collections::BTreeSet;

use super::shared::{
    best_string_suggestion, build_container_units, build_observed_call_contexts,
    build_unit_bindings, collect_callback_bindings, diagram_starts, find_misplaced_registration,
    format_name_list, format_sequence_call, CallbackBinding, CallbackBindings, ContainerUnits,
    SequenceCallContext, UnitBindings,
};
use crate::models::{
    id_leaf, interface_in_scope, template_argument_count, CallbackIndex,
    ComponentDiagramArchitecture, Environment, PublicApiIndex, SequenceDiagramIndex,
};
use crate::results::{ErrorBuilder, ErrorCategory};
use crate::ValidationResult;

#[derive(Clone, Copy)]
enum BoundaryDirection {
    /// Actor calls a SEooC element.
    Incoming,
    /// SEooC element calls back an actor.
    Callback,
}

/// Identical findings are reported once.
type ReportedKey = (String, String, String, Vec<(String, String)>);

/// Calls from an actor must use public API operations. Callbacks may use
/// public API interfaces, operations, or resolved callback-value names.
pub fn validate_sequence_public_api_boundary(
    sequence_diagram: &SequenceDiagramIndex,
    public_api: &PublicApiIndex,
    component_diagram: Option<&ComponentDiagramArchitecture>,
) -> ValidationResult {
    let mut result = ValidationResult::default();
    let mut reported: BTreeSet<ReportedKey> = BTreeSet::new();
    let mut reported_templates = BTreeSet::new();
    let (unit_bindings, container_units) = match component_diagram {
        Some(component_diagram) => (
            build_unit_bindings(component_diagram),
            build_container_units(component_diagram),
        ),
        None => (UnitBindings::new(), ContainerUnits::new()),
    };

    let calls = build_observed_call_contexts(
        sequence_diagram.observed_calls(),
        &unit_bindings,
        &container_units,
    );
    let callbacks = public_api.callbacks();
    let bindings = collect_callback_bindings(sequence_diagram.call_flow(), &calls, public_api);
    let diagram_starts = diagram_starts(sequence_diagram.call_flow(), calls.len());

    for (index, (call, call_bindings)) in calls.iter().zip(&bindings).enumerate() {
        let (direction, element_interfaces) =
            match (call.caller_environment, call.callee_environment) {
                (Some(Environment::Actor), None) => (
                    BoundaryDirection::Incoming,
                    &call.callee_provided_interfaces,
                ),
                (None, Some(Environment::Actor)) => (
                    BoundaryDirection::Callback,
                    &call.caller_required_interfaces,
                ),
                _ => continue,
            };

        let method_name = call.label.method_name.as_str();
        if method_name.is_empty() {
            continue;
        }

        let scope = public_api.public_scope(element_interfaces);

        let (key, error) = match direction {
            BoundaryDirection::Callback => {
                if let Some(registered) = call_bindings.get(method_name) {
                    match check_registered_callback(
                        call,
                        method_name,
                        registered,
                        &scope,
                        callbacks,
                    ) {
                        Ok(()) => continue,
                        Err(error) => (callback_key(call, method_name, call_bindings), error),
                    }
                } else if is_declared(public_api, direction, &scope, method_name, None) {
                    continue;
                } else {
                    let provided_scope = public_api.public_scope(&call.caller_provided_interfaces);
                    match check_callback_value(
                        call,
                        method_name,
                        &provided_scope,
                        &scope,
                        callbacks,
                    ) {
                        Some(Ok(())) => continue,
                        Some(Err(error)) => (callback_key(call, method_name, call_bindings), error),
                        None => {
                            let hint = find_misplaced_registration(
                                &calls[diagram_starts[index]..index],
                                method_name,
                                public_api,
                            );
                            (
                                boundary_key(call, method_name),
                                boundary_error(
                                    public_api,
                                    call,
                                    method_name,
                                    method_name,
                                    direction,
                                    &scope,
                                    hint.as_deref(),
                                ),
                            )
                        }
                    }
                }
            }
            BoundaryDirection::Incoming => {
                let last_unqualified_name = call
                    .label
                    .qualifier
                    .as_ref()
                    .map(|qualifier| qualifier.name.unqualified_name());
                if is_declared(
                    public_api,
                    direction,
                    &scope,
                    method_name,
                    last_unqualified_name,
                ) {
                    let arguments = &call.label.template_arguments;
                    if let Some(maximum) = public_api.exceeded_template_argument_maximum(
                        &scope,
                        last_unqualified_name,
                        method_name,
                        template_argument_count(arguments),
                    ) {
                        let key = (
                            call.caller_unit.clone(),
                            call.callee_unit.clone(),
                            call.label.qualifier.as_ref().map(|q| q.raw_text.clone()),
                            method_name.to_string(),
                            arguments
                                .iter()
                                .map(|arg| arg.raw_text.clone())
                                .collect::<Vec<_>>(),
                        );
                        if reported_templates.insert(key) {
                            result.add_failure(template_argument_error(call, maximum));
                        }
                    }
                    continue;
                }
                let qualified_method_name = call.label.qualifier.as_ref().map_or_else(
                    || method_name.to_string(),
                    |qualifier| format!("{}::{method_name}", qualifier.raw_text),
                );
                (
                    boundary_key(call, &qualified_method_name),
                    boundary_error(
                        public_api,
                        call,
                        method_name,
                        qualified_method_name.as_str(),
                        direction,
                        &scope,
                        None,
                    ),
                )
            }
        };
        if reported.insert(key) {
            result.add_failure(error);
        }
    }

    result
}

fn template_argument_error(call: &SequenceCallContext, maximum: usize) -> Finding {
    let sequence_call =
        format_sequence_call(&call.caller_unit, &call.callee_unit, &call.label.raw_label);
    let (source_file, source_line) = call.source_location.display();
    ErrorBuilder::new("sequence-public-api.too-many-template-arguments")
        .category(ErrorCategory::Method)
        .at(&call.source_location)
        .title(format!("too many explicit template arguments in {sequence_call}"))
        .field("sequence call", sequence_call)
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string())
        .field(
            "detail",
            format!(
                "the call supplies {} template argument(s), but public API candidates accept at most {maximum}",
                call.label.template_arguments.len()
            ),
        )
        .fix("reduce the explicit template arguments or correct the public API declarations")
        .build()
}

fn boundary_key(call: &SequenceCallContext, name: &str) -> ReportedKey {
    (
        call.caller_unit.clone(),
        call.callee_unit.clone(),
        name.to_string(),
        Vec::new(),
    )
}

fn callback_key(
    call: &SequenceCallContext,
    method_name: &str,
    bindings: &CallbackBindings,
) -> ReportedKey {
    let registered = bindings
        .get(method_name)
        .into_iter()
        .flatten()
        .map(|binding| (binding.callback_type_id.clone(), binding.owner.clone()))
        .collect();
    (
        call.caller_unit.clone(),
        call.callee_unit.clone(),
        call.label.raw_label.clone(),
        registered,
    )
}

/// `qualified_method_name` may include the qualifier; suggestions use the unqualified method name.
fn boundary_error(
    public_api: &PublicApiIndex,
    call: &SequenceCallContext,
    method_name: &str,
    qualified_method_name: &str,
    direction: BoundaryDirection,
    scope: &BTreeSet<String>,
    hint: Option<&str>,
) -> Finding {
    let candidates = boundary_candidates(public_api, direction, scope);
    format_boundary_call_error(
        call,
        qualified_method_name,
        direction,
        scope,
        best_string_suggestion(method_name, candidates.iter().map(String::as_str)).as_deref(),
        hint,
    )
}

/// Checks a callback labelled with a callback value name. `None` when the
/// label names no callback value.
fn check_callback_value(
    call: &SequenceCallContext,
    method_name: &str,
    provided_scope: &BTreeSet<String>,
    required_scope: &BTreeSet<String>,
    callbacks: &CallbackIndex,
) -> Option<Result<(), Finding>> {
    let required_types =
        callbacks.callback_types_named_by(method_name, provided_scope, required_scope);
    match required_types.len() {
        0 => {
            let all_types =
                callbacks.callback_types_named_by(method_name, provided_scope, &BTreeSet::new());
            let type_id = all_types.iter().next()?;
            Some(Err(not_required_error(call, method_name, type_id)))
        }
        1 => {
            let type_id = required_types.iter().next().expect("one callback type");
            Some(check_arity(call, method_name, type_id, callbacks))
        }
        _ => Some(Err(format_callback_error(
            "sequence-public-api.ambiguous-callback-name",
            call,
            method_name,
            "callback parameter name is ambiguous",
            format!("\"{method_name}\" names callback parameters with multiple callback types"),
            "use a uniquely named callback parameter or register the callback in this sequence",
        ))),
    }
}

fn check_registered_callback(
    call: &SequenceCallContext,
    method_name: &str,
    registered: &[CallbackBinding],
    required_scope: &BTreeSet<String>,
    callbacks: &CallbackIndex,
) -> Result<(), Finding> {
    let [binding] = registered else {
        return Err(format_callback_error(
            "sequence-public-api.ambiguous-callback-binding",
            call,
            method_name,
            "registered callback binding is ambiguous",
            format!(
                "\"{method_name}\" is bound to multiple callback values or types across sequence branches"
            ),
            "use a distinct callback argument name in each branch",
        ));
    };
    if !interface_in_scope(required_scope, &binding.callback_type_id) {
        return Err(not_required_error(
            call,
            method_name,
            &binding.callback_type_id,
        ));
    }
    if binding.owner != call.callee_unit {
        return Err(format_callback_error(
            "sequence-public-api.callback-wrong-actor",
            call,
            method_name,
            "callback is invoked on a different actor than the one that registered it",
            format!(
                "\"{method_name}\" was registered by actor \"{}\" at {}",
                binding.owner, binding.registration_location
            ),
            "invoke the callback on the actor that registered the callback value",
        ));
    }
    check_arity(call, method_name, &binding.callback_type_id, callbacks)
}

fn not_required_error(
    call: &SequenceCallContext,
    method_name: &str,
    callback_type_id: &str,
) -> Finding {
    format_callback_error(
        "sequence-public-api.callback-not-required",
        call,
        method_name,
        "callback type is not required by the calling element",
        format!(
            "\"{callback_type_id}\" is not among the public callback interfaces required by \"{}\"",
            call.caller_unit
        ),
        "add the callback interface as a required interface in the component diagram",
    )
}

/// A `...` argument stands for unspecified arguments and skips the check.
fn check_arity(
    call: &SequenceCallContext,
    method_name: &str,
    callback_type_id: &str,
    callbacks: &CallbackIndex,
) -> Result<(), Finding> {
    let arguments = &call.label.arguments;
    if arguments
        .iter()
        .any(|argument| argument.raw_text.trim() == "...")
    {
        return Ok(());
    }
    let Some(arities) = callbacks.callback_arities(callback_type_id) else {
        return Ok(());
    };
    if arities.iter().any(|arity| arity.accepts(arguments.len())) {
        return Ok(());
    }
    let expected = arities
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" or ");
    Err(format_callback_error(
        "sequence-public-api.callback-argument-count",
        call,
        method_name,
        "callback argument count does not match operator()",
        format!(
            "{callback_type_id}::operator() takes {expected} argument(s), but the sequence label passes {}",
            arguments.len()
        ),
        "pass the number of arguments declared by callback operator()",
    ))
}

fn format_callback_error(
    rule: &'static str,
    call: &SequenceCallContext,
    method_name: &str,
    title: &str,
    detail: String,
    fix: &str,
) -> Finding {
    let sequence_call = format_sequence_call(&call.caller_unit, &call.callee_unit, method_name);
    let (source_file, source_line) = call.source_location.display();
    ErrorBuilder::new(rule)
        .category(ErrorCategory::Method)
        .at(&call.source_location)
        .title(format!(
            "callback \"{method_name}\" from sequence call {sequence_call}: {title}"
        ))
        .field("sequence call", sequence_call)
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string())
        .field("detail", detail)
        .fix(fix)
        .build()
}

fn is_declared(
    public_api: &PublicApiIndex,
    direction: BoundaryDirection,
    scope: &BTreeSet<String>,
    method_name: &str,
    qualifier: Option<&str>,
) -> bool {
    if scope.is_empty() {
        return match direction {
            BoundaryDirection::Incoming => {
                public_api.declares_method_qualified(qualifier, method_name)
            }
            BoundaryDirection::Callback => {
                public_api.declares_interface(method_name)
                    || public_api.declares_method_qualified(qualifier, method_name)
            }
        };
    }

    scope.iter().any(|interface_id| {
        (qualifier.is_none_or(|name| id_leaf(interface_id) == name)
            && public_api.interface_declares_method(interface_id, method_name))
            || (matches!(direction, BoundaryDirection::Callback)
                && public_api.is_interface_named(interface_id, method_name))
    })
}

fn boundary_candidates(
    public_api: &PublicApiIndex,
    direction: BoundaryDirection,
    scope: &BTreeSet<String>,
) -> Vec<String> {
    let callback = matches!(direction, BoundaryDirection::Callback);

    if scope.is_empty() {
        let mut candidates: Vec<String> = public_api.method_names().map(str::to_string).collect();
        if callback {
            candidates.extend(public_api.api_names().cloned());
        }
        return candidates;
    }

    let mut candidates = Vec::new();
    for interface_id in scope {
        candidates.extend(
            public_api
                .interface_method_names(interface_id)
                .map(str::to_string),
        );
        if callback {
            candidates.push(id_leaf(interface_id).to_string());
        }
    }
    candidates
}

fn format_boundary_call_error(
    call: &SequenceCallContext,
    qualified_method_name: &str,
    direction: BoundaryDirection,
    scope: &BTreeSet<String>,
    suggested: Option<&str>,
    hint: Option<&str>,
) -> Finding {
    let sequence_call =
        format_sequence_call(&call.caller_unit, &call.callee_unit, qualified_method_name);
    let (source_file, source_line) = call.source_location.display();
    let (rule, title, fix, suggestion_subject) = match direction {
        BoundaryDirection::Incoming => (
            "sequence-public-api.undeclared-call",
            format!(
                "sequence function \"{qualified_method_name}\" from actor call {sequence_call} in the sequence diagram not found in the public API diagram"
            ),
            format!(
                "add method \"{qualified_method_name}\" to a public API interface in the public API diagram, or call a declared public API operation in sequence call {sequence_call}"
            ),
            "method",
        ),
        BoundaryDirection::Callback => (
            "sequence-public-api.undeclared-callback",
            format!(
                "callback \"{qualified_method_name}\" from sequence call {sequence_call} in the sequence diagram not found in the public API diagram"
            ),
            format!(
                "label the callback with its public API interface name or operation, or declare \"{qualified_method_name}\" in the public API diagram"
            ),
            "interface or method",
        ),
    };

    let mut error = ErrorBuilder::new(rule)
        .category(ErrorCategory::Method)
        .at(&call.source_location)
        .title(title)
        .field("sequence call", sequence_call)
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string());

    if !scope.is_empty() {
        let interfaces = format_name_list(scope);
        let detail = match direction {
            BoundaryDirection::Incoming => format!(
                "\"{}\" provides public API interface(s) {interfaces}; none declares the method",
                call.callee_unit
            ),
            BoundaryDirection::Callback => format!(
                "\"{}\" requires public API interface(s) {interfaces}; the label names none of them or their methods",
                call.caller_unit
            ),
        };
        error = error.field("detail", detail);
    }

    if let Some(hint) = hint {
        error = error.field("hint", hint);
    }

    if let Some(suggested) = suggested {
        error = error.suggest(qualified_method_name, Some(suggestion_subject), suggested);
    }

    error.fix(fix).build()
}

#[cfg(test)]
#[path = "test/sequence_public_api_boundary_validator_test.rs"]
mod tests;
