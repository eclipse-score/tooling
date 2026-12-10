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

//! A sequence diagram as a flat list of calls, replies, activations and group
//! markers, and the walk over its groups.

use sequence_logic::{
    Block, BranchCase, CaseMerge, EarlyExit, LifecycleAction, Loop, MessageKind, Node,
    ParallelBranch, ParticipantId, SourceLocation,
};

use super::refs::arch_ref_target;
use super::{Lifeline, WindowCall};

/// Text of the `ref over <receiver>` that ends an asynchronous window.
const WINDOW_END_MARKER: &str = "score-window-end";

pub(super) enum Item {
    Call(WindowCall),
    Reply {
        from: Lifeline,
        to: Lifeline,
    },
    Activate(Lifeline),
    Deactivate(Lifeline),
    WindowEnd(Option<Lifeline>, SourceLocation),
    ArchRef {
        participants: Vec<Lifeline>,
        target_name: Option<String>,
        source_location: SourceLocation,
    },
    /// A group opens; its context label.
    Open(CaseMerge, String),
    /// Start of the next case of the open group; its context label.
    Case(String),
    Close,
}

/// A case of a group.
pub(super) struct GroupCase<'a> {
    /// Context label, e.g. `loop "for all fields"`.
    pub label: String,
    pub block: &'a Block,
    pub source_location: &'a SourceLocation,
}

/// A node with nested blocks: `alt`/`opt`, `loop`, `par` or `break`.
pub(super) struct Group<'a> {
    pub merge: CaseMerge,
    pub cases: Vec<GroupCase<'a>>,
}

/// The group of `node`, `None` for any other node.
pub(super) fn group_of(node: &Node) -> Option<Group<'_>> {
    let (merge, cases) = match node {
        Node::Branch(branch) => (
            if branch.cases.len() > 1 {
                CaseMerge::OneOf
            } else {
                CaseMerge::Skippable
            },
            branch
                .cases
                .iter()
                .map(|case| GroupCase {
                    label: case_label(case),
                    block: &case.block,
                    source_location: &case.source_location,
                })
                .collect(),
        ),
        Node::Loop(loop_node) => (
            CaseMerge::Skippable,
            vec![GroupCase {
                label: loop_label(loop_node),
                block: &loop_node.block,
                source_location: &loop_node.source_location,
            }],
        ),
        Node::Parallel(parallel) => (
            CaseMerge::AllOf,
            parallel
                .branches
                .iter()
                .map(|branch| GroupCase {
                    label: parallel_label(branch),
                    block: &branch.block,
                    source_location: &branch.source_location,
                })
                .collect(),
        ),
        Node::EarlyExit(early_exit) => (
            CaseMerge::Skippable,
            vec![GroupCase {
                label: break_label(early_exit),
                block: &early_exit.block,
                source_location: &early_exit.source_location,
            }],
        ),
        _ => return None,
    };
    Some(Group { merge, cases })
}

fn case_label(case: &BranchCase) -> String {
    context_label("case", case.condition.as_deref())
}

fn loop_label(loop_node: &Loop) -> String {
    context_label("loop", loop_node.condition.as_deref())
}

fn parallel_label(branch: &ParallelBranch) -> String {
    context_label("par", branch.label.as_deref())
}

fn break_label(early_exit: &EarlyExit) -> String {
    context_label("break", early_exit.reason.as_deref())
}

/// `kind "text"`, or `kind` without text.
fn context_label(kind: &str, text: Option<&str>) -> String {
    match text.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => format!("{kind} \"{text}\""),
        None => kind.to_string(),
    }
}

/// Source-ordered calls, replies and activations; groups are marked by
/// `Open`, `Case` and `Close`.
pub(super) fn flatten(
    block: &Block,
    lifeline: &impl Fn(Option<&ParticipantId>) -> Lifeline,
    items: &mut Vec<Item>,
) {
    for node in &block.items {
        if let Some(group) = group_of(node) {
            if group.cases.is_empty() {
                continue;
            }
            for (index, case) in group.cases.iter().enumerate() {
                items.push(if index == 0 {
                    Item::Open(group.merge, case.label.clone())
                } else {
                    Item::Case(case.label.clone())
                });
                flatten(case.block, lifeline, items);
            }
            items.push(Item::Close);
            continue;
        }
        match node {
            Node::Interaction(interaction) => {
                let from = lifeline(interaction.sender.as_ref());
                let to = lifeline(interaction.receiver.as_ref());
                match interaction.kind {
                    MessageKind::SynchCall | MessageKind::AsynchCall => {
                        interaction
                            .validate_label()
                            .expect("invalid structured call data; regenerate sequence data");
                        items.push(Item::Call(WindowCall {
                            from,
                            to,
                            label: interaction
                                .message
                                .clone()
                                .expect("call label checked above"),
                            asynchronous: interaction.kind == MessageKind::AsynchCall,
                            source_location: interaction.source_location.clone(),
                        }));
                    }
                    MessageKind::Reply => items.push(Item::Reply { from, to }),
                    MessageKind::Create | MessageKind::Delete => {}
                }
            }
            Node::Lifecycle(lifecycle) => match lifecycle.action {
                LifecycleAction::Activate => {
                    items.push(Item::Activate(lifeline(Some(&lifecycle.participant))));
                }
                LifecycleAction::Deactivate => {
                    items.push(Item::Deactivate(lifeline(Some(&lifecycle.participant))));
                }
                LifecycleAction::Create | LifecycleAction::Destroy => {}
            },
            Node::Reference(reference)
                if reference.text.as_deref().map(str::trim) == Some(WINDOW_END_MARKER) =>
            {
                let participant = (reference.participants.len() == 1)
                    .then(|| lifeline(reference.participants.first()));
                items.push(Item::WindowEnd(
                    participant,
                    reference.source_location.clone(),
                ));
            }
            Node::Reference(reference) => {
                if let Some(target_name) = reference.text.as_deref().and_then(arch_ref_target) {
                    items.push(Item::ArchRef {
                        participants: reference
                            .participants
                            .iter()
                            .map(|participant| lifeline(Some(participant)))
                            .collect(),
                        target_name,
                        source_location: reference.source_location.clone(),
                    });
                }
            }
            _ => {}
        }
    }
}
