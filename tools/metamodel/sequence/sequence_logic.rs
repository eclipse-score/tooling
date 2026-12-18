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
pub use source_location::SourceLocation;
use std::sync::Arc;

pub use call_label;
pub use call_label::*;

/// For a PlantUML sequence diagram, this is the `uid` of the participant
/// ([`SequenceParticipant::uid`]).
///
/// For C++ code, this is typically the object/class identifier resolved from
/// the call site.
pub type ParticipantId = Arc<str>;

/// A reference fragment.
///
/// PlantUML: ref over A,B : Authentication
/// C++: Optional for the first version
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reference {
    pub participants: Vec<ParticipantId>,
    pub text: Option<String>,
    pub source_location: SourceLocation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifecycleAction {
    Create,
    Activate,
    Deactivate,
    Destroy,
}

/// Participant lifecycle.
///
/// create: auto foo = std::make_shared<Foo>();
/// activate:
/// deactivate
/// destroy: delete foo;
/// C++: Optional for the first version
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticipantLifecycle {
    pub participant: ParticipantId,
    pub action: LifecycleAction,
    pub source_location: SourceLocation,
}

/// Early exit from the current interaction.
///
/// PlantUML: break
/// C++: return
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EarlyExit {
    pub reason: Option<String>,
    pub block: Block,
    pub source_location: SourceLocation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParallelBranch {
    pub label: Option<String>,
    pub block: Block,
    pub source_location: SourceLocation,
}

/// Parallel execution.
///
/// PlantUML: par-else
/// C++: std::thread / std::async / co_await
///
/// Note: First version can ignore the C++ mapping, as it is not a direct equivalent
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parallel {
    pub branches: Vec<ParallelBranch>,
}

/// Loop execution.
///
/// PlantUML: loop ...
/// C++: while (...) / do-while (...) / for (...)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Loop {
    pub condition: Option<String>,
    pub block: Block,
    pub source_location: SourceLocation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BranchCase {
    pub condition: Option<String>,
    pub block: Block,
    pub source_location: SourceLocation,
}

/// Conditional execution.
///
/// PlantUML: alt-else, opt
/// C++: `if` / `else if` / `else`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub cases: Vec<BranchCase>,
}

/// The UML message sort of an [`Interaction`].
///
/// PlantUML:
///     `->` synchronous call, `->>` asynchronous call or signal,
///     `-->` / `-->>` reply, `->**` create, `->!!` delete
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MessageKind {
    #[default]
    SynchCall,
    AsynchCall,
    Reply,
    Create,
    Delete,
}

/// A message between two participants.
///
/// PlantUML:
///     1) A -> B : foo()
///     2) A --> B : result
/// C++:
///     class A {
///         void func(B& b) { b.foo(); }
///     }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Interaction {
    /// None represents a PlantUML lost/found endpoint.
    pub sender: Option<ParticipantId>,
    /// None represents a PlantUML lost/found endpoint.
    pub receiver: Option<ParticipantId>,
    /// Present for every kind; absent and empty source text are normalized to empty raw text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<Arc<CallLabel>>,
    #[serde(default)]
    pub kind: MessageKind,
    pub source_location: SourceLocation,
}

impl Interaction {
    /// Validate structured transport without interpreting message syntax.
    pub fn validate_label(&self) -> Result<(), String> {
        self.message
            .as_ref()
            .map(|_| ())
            .ok_or_else(|| "missing structured label; regenerate sequence data".into())
    }
}

/// How the open state (calls awaiting a reply, activations) after a group
/// follows from the state at the end of its cases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseMerge {
    /// The group may be skipped (`opt`, `loop`, `break`): the start state stays.
    Skippable,
    /// One case runs (`alt`): the case that keeps most open wins. A single
    /// case may be skipped.
    OneOf,
    /// Every branch runs (`par`): the branch that keeps fewest open wins.
    AllOf,
    /// The group is a plain scope: the state at its end stays.
    Last,
}

/// Open state of a group at its start and at the end of each case.
#[derive(Debug, Clone)]
pub struct GroupState<T> {
    merge: CaseMerge,
    start: Vec<T>,
    ends: Vec<Vec<T>>,
}

impl<T: Clone> GroupState<T> {
    pub fn new(merge: CaseMerge, start: Vec<T>) -> Self {
        Self {
            merge,
            start,
            ends: Vec::new(),
        }
    }

    /// The next case starts: `current` is the end of the previous case and
    /// becomes the start state again.
    pub fn next_case(&mut self, current: &mut Vec<T>) {
        let end = std::mem::replace(current, self.start.clone());
        self.ends.push(end);
    }

    /// Open state after the group, given the end state of its last case.
    pub fn finish(mut self, current: Vec<T>) -> Vec<T> {
        self.ends.push(current);
        let longest = |a: Vec<T>, b: Vec<T>| if b.len() > a.len() { b } else { a };
        let shortest = |a: Vec<T>, b: Vec<T>| if b.len() < a.len() { b } else { a };
        match self.merge {
            CaseMerge::Skippable => self.start,
            CaseMerge::OneOf if self.ends.len() > 1 => {
                self.ends.into_iter().reduce(longest).unwrap_or(self.start)
            }
            CaseMerge::OneOf => self.start,
            CaseMerge::AllOf => self.ends.into_iter().reduce(shortest).unwrap_or(self.start),
            CaseMerge::Last => self.ends.pop().unwrap_or(self.start),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Node {
    Interaction(Interaction),
    Branch(Branch),
    Loop(Loop),
    Parallel(Parallel),
    EarlyExit(EarlyExit),
    Lifecycle(ParticipantLifecycle),
    Reference(Reference),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Block {
    pub items: Vec<Node>,
}

/// A participant in a sequence diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ParticipantType {
    Participant,
    Actor,
    Boundary,
    Control,
    Entity,
    Queue,
    Database,
    Collections,
}

/// A participant in a sequence diagram.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SequenceParticipant {
    pub display_name: String,
    pub alias: Option<String>,
    /// Identifier of the participant: its name as an identifier path.
    /// See `element-identifiers.md`, Rule A.
    pub uid: String,
    pub participant_type: ParticipantType,
    pub source_location: SourceLocation,
    pub stereotype: Option<String>,
}

/// Root of a resolved sequence behavior tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SequenceTree {
    pub name: Option<String>,
    /// Source path of the diagram file (`--source-name`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default)]
    pub participants: Vec<SequenceParticipant>,
    pub root: Block,
}
