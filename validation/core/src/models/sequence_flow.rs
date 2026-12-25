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

//! Source-ordered walk over a sequence tree. Combined fragments are reported
//! as `Open`, `Case` and `Close` so that consumers decide how the cases of a
//! group continue the path through the diagram.

use sequence_logic::{Block, Interaction, Node};

/// How the cases of a group continue the path through the diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// `alt` with `else`: one case runs.
    Alternatives,
    /// `opt`, `alt` without `else`, `loop`: may be skipped.
    Optional,
    /// `break`: leaves the enclosing flow, later messages do not follow it.
    EarlyExit,
    /// `par`: every branch runs.
    Parallel,
}

pub(crate) enum FlowEvent<'a> {
    Interaction(&'a Interaction),
    Open(Group),
    /// Start of the next case of the open group.
    Case,
    Close,
}

pub(crate) fn walk<'a>(block: &'a Block, visit: &mut impl FnMut(FlowEvent<'a>)) {
    for node in &block.items {
        match node {
            Node::Interaction(interaction) => visit(FlowEvent::Interaction(interaction)),
            Node::Branch(branch) => {
                let group = if branch.cases.len() > 1 {
                    Group::Alternatives
                } else {
                    Group::Optional
                };
                visit(FlowEvent::Open(group));
                for (index, case) in branch.cases.iter().enumerate() {
                    if index > 0 {
                        visit(FlowEvent::Case);
                    }
                    walk(&case.block, visit);
                }
                visit(FlowEvent::Close);
            }
            Node::Loop(loop_node) => {
                visit(FlowEvent::Open(Group::Optional));
                walk(&loop_node.block, visit);
                visit(FlowEvent::Close);
            }
            Node::Parallel(parallel) => {
                visit(FlowEvent::Open(Group::Parallel));
                for (index, branch) in parallel.branches.iter().enumerate() {
                    if index > 0 {
                        visit(FlowEvent::Case);
                    }
                    walk(&branch.block, visit);
                }
                visit(FlowEvent::Close);
            }
            Node::EarlyExit(early_exit) => {
                visit(FlowEvent::Open(Group::EarlyExit));
                walk(&early_exit.block, visit);
                visit(FlowEvent::Close);
            }
            Node::Lifecycle(_) | Node::Reference(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sequence_logic::{
        Branch, BranchCase, EarlyExit, Loop, MessageKind, Parallel, ParallelBranch, SourceLocation,
    };

    fn call(message: &str) -> Node {
        Node::Interaction(Interaction {
            sender: Some("a".to_string().into()),
            receiver: Some("b".to_string().into()),
            message: parser_core::call_label_parser::label(MessageKind::SynchCall, message)
                .expect("valid message label"),
            kind: MessageKind::SynchCall,
            source_location: SourceLocation::new("test.puml", 1),
        })
    }

    fn block(items: Vec<Node>) -> Block {
        Block { items }
    }

    fn trace(root: &Block) -> Vec<String> {
        let mut events = Vec::new();
        walk(root, &mut |event| {
            events.push(match event {
                FlowEvent::Interaction(interaction) => {
                    interaction.message.as_ref().unwrap().raw_label.clone()
                }
                FlowEvent::Open(group) => format!("open {group:?}"),
                FlowEvent::Case => "case".to_string(),
                FlowEvent::Close => "close".to_string(),
            });
        });
        events
    }

    fn case(items: Vec<Node>) -> BranchCase {
        BranchCase {
            condition: None,
            block: block(items),
            source_location: SourceLocation::new("test.puml", 1),
        }
    }

    #[test]
    fn branch_with_several_cases_is_alternatives_and_one_case_is_optional() {
        let root = block(vec![
            Node::Branch(Branch {
                cases: vec![case(vec![call("a")]), case(vec![call("b")])],
            }),
            Node::Branch(Branch {
                cases: vec![case(vec![call("c")])],
            }),
        ]);

        assert_eq!(
            trace(&root),
            [
                "open Alternatives",
                "a",
                "case",
                "b",
                "close",
                "open Optional",
                "c",
                "close"
            ]
        );
    }

    #[test]
    fn loop_break_and_parallel_map_to_their_groups() {
        let location = SourceLocation::new("test.puml", 1);
        let root = block(vec![
            Node::Loop(Loop {
                condition: None,
                block: block(vec![call("a")]),
                source_location: location.clone(),
            }),
            Node::EarlyExit(EarlyExit {
                reason: None,
                block: block(vec![call("b")]),
                source_location: location.clone(),
            }),
            Node::Parallel(Parallel {
                branches: vec![
                    ParallelBranch {
                        label: None,
                        block: block(vec![call("c")]),
                        source_location: location.clone(),
                    },
                    ParallelBranch {
                        label: None,
                        block: block(vec![call("d")]),
                        source_location: location,
                    },
                ],
            }),
        ]);

        assert_eq!(
            trace(&root),
            [
                "open Optional",
                "a",
                "close",
                "open EarlyExit",
                "b",
                "close",
                "open Parallel",
                "c",
                "case",
                "d",
                "close"
            ]
        );
    }
}
