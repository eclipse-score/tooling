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

//! The window of an entry call: the items from the call to its reply,
//! deactivation or, for an asynchronous call, its end marker.

use sequence_logic::{CaseMerge, GroupState};

use super::flatten::Item;
use super::{within, Lifeline, WindowCall, ZoomEntry};
use crate::models::architecture_tree::ArchitectureTree;

/// An entry call and the diagram it is in.
pub(super) struct Entry<'a> {
    pub diagram: &'a str,
    pub source: Option<&'a str>,
    pub call: &'a WindowCall,
    pub container: &'a str,
    pub leads_diagram: bool,
    pub context: &'a [String],
}

/// A call into the container that is not replied to yet.
#[derive(Clone, Copy)]
struct Pending<'a> {
    caller: &'a Lifeline,
    callee: &'a Lifeline,
    /// The call activated its callee (`++` or `activate` right after it).
    activated: bool,
}

/// The window of an entry. `boundaries`, `callbacks` and `refs` are offsets
/// into the items after the entry.
pub(super) struct Window {
    pub entry: ZoomEntry,
    /// Window ends over the receiver (only with `async_boundary`).
    pub boundaries: Vec<usize>,
    /// Calls into the container from elements that the window called.
    pub callbacks: Vec<usize>,
    /// `arch-ref` fragments inside the window.
    pub refs: Vec<usize>,
}

/// Follows an entry to its reply/deactivation, or with `async_boundary` to its
/// `score-window-end`. Other cases of an enclosing `alt` are not part of the
/// window.
pub(super) fn window(
    tree: &ArchitectureTree,
    entry: &Entry<'_>,
    mut enclosing: Vec<CaseMerge>,
    following: &[Item],
    async_boundary: bool,
) -> Window {
    let container = entry.container;
    let receiver = &entry.call.to;
    let mut calls = Vec::new();
    let mut pending = vec![Pending {
        caller: &entry.call.from,
        callee: receiver,
        activated: false,
    }];
    let mut frames: Vec<GroupState<Pending<'_>>> = Vec::new();
    let mut skipping: Option<usize> = None;
    let mut nested_activations = 0usize;
    // Receiver of a call that just became pending: its activation is that call's.
    let mut activated_by_call = Some(receiver);
    // Callee whose activation the reply just before this item ended, as in
    // `C --> Y --`: the `deactivate` that follows belongs to that call.
    let mut replied_activation: Option<&Lifeline> = None;
    let mut closed = false;
    let mut boundaries = Vec::new();
    let mut callbacks = Vec::new();
    let mut refs = Vec::new();
    let mut called: Vec<&Lifeline> = Vec::new();

    for (offset, item) in following.iter().enumerate() {
        if let Some(depth) = skipping.as_mut() {
            match item {
                Item::Open(..) => *depth += 1,
                Item::Close if *depth == 0 => {
                    skipping = None;
                    enclosing.pop();
                }
                Item::Close => *depth -= 1,
                _ => {}
            }
            continue;
        }

        let activated = activated_by_call.take();
        let replied = replied_activation.take();
        match item {
            Item::Open(merge, _) => frames.push(GroupState::new(*merge, pending.clone())),
            Item::Case(_) => match frames.last_mut() {
                Some(frame) => frame.next_case(&mut pending),
                None if enclosing.last() != Some(&CaseMerge::AllOf) => skipping = Some(0),
                None => {}
            },
            Item::Close => match frames.pop() {
                Some(frame) => pending = frame.finish(std::mem::take(&mut pending)),
                None => {
                    enclosing.pop();
                }
            },
            // The path ended: the rest of its case is after the window.
            _ if pending.is_empty() => {}
            Item::ArchRef { .. } => refs.push(offset),
            Item::Call(call) => {
                calls.push(call.clone());
                if within(tree, &call.from, container) {
                    called.push(&call.to);
                } else if within(tree, &call.to, container) && called.contains(&&call.from) {
                    callbacks.push(offset);
                }
                if !call.asynchronous
                    && within(tree, &call.to, container)
                    && !within(tree, &call.from, container)
                {
                    pending.push(Pending {
                        caller: &call.from,
                        callee: &call.to,
                        activated: false,
                    });
                    activated_by_call = Some(&call.to);
                }
            }
            Item::Reply { from, to } => {
                if within(tree, from, container)
                    && pending.last().is_some_and(|call| call.caller == to)
                    && (!async_boundary || pending.len() > 1)
                {
                    if let Some(answered) = pending.pop().filter(|call| call.activated) {
                        replied_activation = Some(answered.callee);
                    }
                }
            }
            Item::Activate(participant) => {
                if activated == Some(participant) {
                    if let Some(call) = pending.last_mut().filter(|c| c.callee == participant) {
                        call.activated = true;
                    }
                } else if participant == receiver {
                    nested_activations += 1;
                }
            }
            Item::Deactivate(participant) => {
                if replied == Some(participant) {
                    // Ends the activation of the call that was just replied to.
                } else if participant == receiver && nested_activations > 0 {
                    nested_activations -= 1;
                } else if let Some(index) = pending.iter().rposition(|c| c.callee == participant) {
                    if index == 0 && !async_boundary {
                        pending.clear();
                    } else if index != 0 {
                        pending.remove(index);
                    }
                }
            }
            Item::WindowEnd(participant, _) => {
                if async_boundary && participant.as_ref() == Some(receiver) {
                    boundaries.push(offset);
                    pending.clear();
                }
            }
        }

        if pending.is_empty() && frames.is_empty() {
            closed = true;
            break;
        }
    }

    Window {
        entry: ZoomEntry {
            diagram: entry.diagram.to_string(),
            source: entry.source.map(str::to_string),
            sender: entry.call.from.clone(),
            container: container.to_string(),
            method: entry.call.method.clone(),
            arguments: entry.call.arguments.clone(),
            asynchronous: entry.call.asynchronous,
            source_location: entry.call.source_location.clone(),
            calls,
            refs: Vec::new(),
            closed,
            leads_diagram: entry.leads_diagram,
            context: entry.context.to_vec(),
        },
        boundaries,
        callbacks,
        refs,
    }
}
