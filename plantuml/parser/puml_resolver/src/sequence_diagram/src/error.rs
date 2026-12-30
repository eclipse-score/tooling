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

use diagnostics::{Finding, ToFinding};
use sequence_logic::SourceLocation;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SequenceResolverError {
    #[error("invalid sequence participant `{participant}` at {source_location}: {reason}")]
    InvalidParticipantIdentifier {
        participant: String,
        reason: String,
        source_location: SourceLocation,
    },

    #[error("duplicate sequence participant id {participant_id} at {source_location}")]
    DuplicateParticipantId {
        participant_id: String,
        source_location: SourceLocation,
    },

    #[error("duplicate sequence participant name `{reference}` at {source_location}")]
    DuplicateParticipantReference {
        reference: String,
        source_location: SourceLocation,
    },

    #[error("unknown sequence participant `{reference}` at {source_location}")]
    UnknownParticipant {
        reference: String,
        source_location: SourceLocation,
    },

    #[error(
        "ambiguous sequence participant `{reference}` at {source_location}: declared in other files as {}",
        uids.join(", ")
    )]
    AmbiguousParticipantReference {
        reference: String,
        /// Distinct uids the reference stands for, sorted.
        uids: Vec<String>,
        source_location: SourceLocation,
    },

    #[error(
        "participant `{participant}` (uid `{uid}`) is used after destroy at {source_location}"
    )]
    DestroyedParticipantUse {
        /// Reference name the author wrote: the alias, else the name.
        participant: String,
        uid: String,
        source_location: SourceLocation,
    },

    #[error(
        "invalid sequence message arrow `{arrow}` at {source_location}: exactly one directional arrowhead is required"
    )]
    InvalidMessageDirection {
        arrow: String,
        source_location: SourceLocation,
    },

    #[error("invalid sequence message label `{label}` at {source_location}: {reason}")]
    InvalidMessageLabel {
        label: String,
        reason: String,
        source_location: SourceLocation,
    },

    #[error("unterminated sequence group at {source_location}, add 'end' to close the group")]
    UnterminatedGroup { source_location: SourceLocation },

    #[error("'else' is not valid in {kind:?} ({source_location}), only supported in alt and par")]
    ElseNotAllowedInGroup {
        kind: sequence_parser::sequence_ast::GroupKind,
        source_location: SourceLocation,
    },

    #[error("'else' is not valid outside a sequence group ({source_location})")]
    ElseOutsideGroup { source_location: SourceLocation },

    #[error(
        "group end kind {found:?} does not match start kind {expected:?} at {source_location}"
    )]
    MismatchedGroupEnd {
        expected: sequence_parser::sequence_ast::GroupKind,
        found: sequence_parser::sequence_ast::GroupKind,
        source_location: SourceLocation,
    },
}

impl ToFinding for SequenceResolverError {
    fn to_finding(&self) -> Finding {
        let (rule, location) = match self {
            Self::InvalidParticipantIdentifier {
                source_location, ..
            } => ("sequence-resolver.invalid-participant", source_location),
            Self::DuplicateParticipantId {
                source_location, ..
            } => (
                "sequence-resolver.duplicate-participant-id",
                source_location,
            ),
            Self::DuplicateParticipantReference {
                source_location, ..
            } => (
                "sequence-resolver.duplicate-participant-name",
                source_location,
            ),
            Self::UnknownParticipant {
                source_location, ..
            } => ("sequence-resolver.unknown-participant", source_location),
            Self::AmbiguousParticipantReference {
                source_location, ..
            } => ("sequence-resolver.ambiguous-participant", source_location),
            Self::DestroyedParticipantUse {
                source_location, ..
            } => (
                "sequence-resolver.destroyed-participant-use",
                source_location,
            ),
            Self::InvalidMessageDirection {
                source_location, ..
            } => ("sequence-resolver.invalid-arrow", source_location),
            Self::InvalidMessageLabel {
                source_location, ..
            } => ("sequence-resolver.invalid-message-label", source_location),
            Self::UnterminatedGroup {
                source_location, ..
            } => ("sequence-resolver.unterminated-group", source_location),
            Self::ElseNotAllowedInGroup {
                source_location, ..
            } => ("sequence-resolver.else-not-allowed", source_location),
            Self::ElseOutsideGroup {
                source_location, ..
            } => ("sequence-resolver.else-outside-group", source_location),
            Self::MismatchedGroupEnd {
                source_location, ..
            } => ("sequence-resolver.mismatched-group-end", source_location),
        };
        Finding::new(rule, self.to_string()).at(location)
    }
}
