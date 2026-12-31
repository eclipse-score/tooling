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

//! Callback values registered by actors in sequence diagrams. A registration
//! is a call from an actor to a public API operation that passes a plain
//! identifier at a callback-typed parameter; the identifier then names that
//! callback until it is registered again.
//!
//! Bindings do not cross diagrams. After a combined fragment the bindings are
//! merged by its group: alternatives keep what any case leaves, optional
//! fragments also keep the skipped path, parallel branches only override a
//! name when they change it, and an early exit keeps only the bindings from
//! before it.

use std::collections::BTreeMap;

use crate::models::{template_argument_count, CallFlow, Environment, Group, PublicApiIndex};

use super::SequenceCallContext;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::validators) struct CallbackBinding {
    pub(in crate::validators) callback_type_id: String,
    /// Uid of the actor that registered the value.
    pub(in crate::validators) owner: String,
    pub(in crate::validators) registration_location: String,
}

impl CallbackBinding {
    fn same_value(&self, other: &Self) -> bool {
        self.callback_type_id == other.callback_type_id && self.owner == other.owner
    }
}

/// Candidate bindings per callback value name. More than one candidate means
/// the name is ambiguous.
pub(in crate::validators) type CallbackBindings = BTreeMap<String, Vec<CallbackBinding>>;

struct Frame {
    group: Group,
    before: CallbackBindings,
    finished_cases: Vec<CallbackBindings>,
}

/// Index of the first call of the diagram each call belongs to, indexed like
/// the calls.
pub(in crate::validators) fn diagram_starts(flow: &[CallFlow], call_count: usize) -> Vec<usize> {
    let mut starts = vec![0; call_count];
    let (mut start, mut next_call) = (0, 0);
    for event in flow {
        match *event {
            CallFlow::DiagramStart => start = next_call,
            CallFlow::Call(index) => {
                if let Some(slot) = starts.get_mut(index) {
                    *slot = start;
                }
                next_call = index + 1;
            }
            _ => {}
        }
    }
    starts
}

/// Bindings in effect at each call, indexed like `calls`.
pub(in crate::validators) fn collect_callback_bindings(
    flow: &[CallFlow],
    calls: &[SequenceCallContext],
    public_api: &PublicApiIndex,
) -> Vec<CallbackBindings> {
    let mut snapshots = vec![CallbackBindings::new(); calls.len()];
    let mut current = CallbackBindings::new();
    let mut frames: Vec<Frame> = Vec::new();

    for event in flow {
        match *event {
            CallFlow::DiagramStart => {
                current.clear();
                frames.clear();
            }
            CallFlow::Open(group) => frames.push(Frame {
                group,
                before: current.clone(),
                finished_cases: Vec::new(),
            }),
            CallFlow::Case => {
                if let Some(frame) = frames.last_mut() {
                    frame.finished_cases.push(current.clone());
                    current = frame.before.clone();
                }
            }
            CallFlow::Close => {
                if let Some(mut frame) = frames.pop() {
                    frame.finished_cases.push(current);
                    current = merge_cases(frame);
                }
            }
            CallFlow::Call(index) => {
                let Some(call) = calls.get(index) else {
                    continue;
                };
                snapshots[index] = current.clone();
                register_callbacks(call, public_api, &mut current);
            }
        }
    }

    snapshots
}

/// Describes an earlier actor call that passed `name` to a public API
/// operation without a callback-typed parameter at that position.
/// `earlier_calls` are the preceding calls of the same diagram.
pub(in crate::validators) fn find_misplaced_registration(
    earlier_calls: &[SequenceCallContext],
    name: &str,
    public_api: &PublicApiIndex,
) -> Option<String> {
    earlier_calls.iter().rev().find_map(|call| {
        if call.caller_environment != Some(Environment::Actor) || call.callee_environment.is_some()
        {
            return None;
        }
        let arguments = &call.label.arguments;
        let position = arguments
            .iter()
            .position(|argument| registration_value(&argument.raw_text) == Some(name))?;
        let method_name = &call.label.method_name;
        let scope = public_api.public_scope(&call.callee_provided_interfaces);
        let callbacks = public_api.callbacks();
        let count = template_argument_count(&call.label.template_arguments);
        let lacks_callback = if count.is_none_or(|count| count == 0) {
            callbacks.lacks_callback_parameter(&scope, method_name, arguments.len(), position)
        } else {
            callbacks.lacks_callback_parameter_for_templates(
                &scope, method_name, arguments.len(), position, count,
            )
        };
        lacks_callback.then(|| {
                let (file, line) = call.source_location.display();
                format!(
                    "\"{name}\" is passed to \"{method_name}\" at {file}:{line}, which has no callback-typed parameter at that position"
                )
            })
    })
}

fn register_callbacks(
    call: &SequenceCallContext,
    public_api: &PublicApiIndex,
    bindings: &mut CallbackBindings,
) {
    if call.caller_environment != Some(Environment::Actor) || call.callee_environment.is_some() {
        return;
    }
    let arguments = &call.label.arguments;

    let method_name = &call.label.method_name;
    let (file, line) = call.source_location.display();
    let registration_location = format!("{file}:{line}");
    let provided_scope = public_api.public_scope(&call.callee_provided_interfaces);
    for (position, argument) in arguments.iter().enumerate() {
        let Some(value) = registration_value(&argument.raw_text) else {
            continue;
        };
        let callbacks = public_api.callbacks();
        let count = template_argument_count(&call.label.template_arguments);
        let callback_type = if count.is_none_or(|count| count == 0) {
            callbacks.registration_callback_type(
                &provided_scope,
                method_name,
                arguments.len(),
                position,
            )
        } else {
            callbacks.registration_callback_type_for_templates(
                &provided_scope,
                method_name,
                arguments.len(),
                position,
                count,
            )
        };
        let Some(callback_type_id) = callback_type else {
            continue;
        };
        bindings.insert(
            value.to_string(),
            vec![CallbackBinding {
                callback_type_id,
                owner: call.caller_unit.clone(),
                registration_location: registration_location.clone(),
            }],
        );
    }
}

fn merge_cases(frame: Frame) -> CallbackBindings {
    let Frame {
        group,
        before,
        mut finished_cases,
    } = frame;
    match group {
        Group::EarlyExit => before,
        Group::Alternatives => union(&finished_cases),
        Group::Optional => {
            finished_cases.push(before);
            union(&finished_cases)
        }
        Group::Parallel => {
            let mut merged = before.clone();
            for name in finished_cases.iter().flat_map(BTreeMap::keys) {
                let changed: Vec<&Vec<CallbackBinding>> = finished_cases
                    .iter()
                    .filter_map(|case| case.get(name))
                    .filter(|candidates| before.get(name) != Some(*candidates))
                    .collect();
                if changed.is_empty() {
                    continue;
                }
                let mut candidates = Vec::new();
                for changed in changed {
                    add_distinct(&mut candidates, changed);
                }
                merged.insert(name.clone(), candidates);
            }
            merged
        }
    }
}

fn union(states: &[CallbackBindings]) -> CallbackBindings {
    let mut merged = CallbackBindings::new();
    for (name, candidates) in states.iter().flatten() {
        add_distinct(merged.entry(name.clone()).or_default(), candidates);
    }
    merged
}

fn add_distinct(target: &mut Vec<CallbackBinding>, candidates: &[CallbackBinding]) {
    for candidate in candidates {
        if !target.iter().any(|known| known.same_value(candidate)) {
            target.push(candidate.clone());
        }
    }
}

/// The identifier an argument hands over: `cb`, `&cb`, `std::move(cb)` and
/// `std::forward<T>(cb)` all name `cb`.
fn registration_value(argument: &str) -> Option<&str> {
    let argument = trim_registration_layout(argument);
    let value = if let Some(address_of) = argument.strip_prefix('&') {
        address_of
    } else if let Some(moved) = argument.strip_prefix("std::move(") {
        moved.strip_suffix(')')?
    } else if let Some(forwarded) = argument.strip_prefix("std::forward<") {
        let mut depth = 1;
        let close = forwarded.char_indices().find_map(|(index, character)| {
            match character {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(index)
        })?;
        forwarded[close + 1..]
            .trim_start()
            .strip_prefix('(')?
            .strip_suffix(')')?
    } else {
        argument
    };
    let value = trim_registration_layout(value);
    is_plain_identifier(value).then_some(value)
}

fn trim_registration_layout(mut value: &str) -> &str {
    loop {
        value = value.trim();
        if let Some(rest) = value
            .strip_prefix("\\n")
            .or_else(|| value.strip_suffix("\\n"))
        {
            value = rest;
        } else {
            return value;
        }
    }
}

fn is_plain_identifier(value: &str) -> bool {
    if matches!(value, "nullptr" | "true" | "false") {
        return false;
    }
    let mut chars = value.chars();
    matches!(chars.next(), Some(character) if character == '_' || character.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric())
}
