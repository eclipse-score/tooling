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

//! Shared data models for validation inputs and indexed architectures.

mod architecture_tree;
mod bazel_models;
mod callback_models;
mod class_diagram_models;
mod component_diagram_models;
mod sequence_diagram_models;
mod sequence_flow;
mod sequence_refinement_models;
mod shared;
pub(crate) mod type_matching;
pub(crate) mod type_names;

pub(crate) use shared::bazel_label_location;
use shared::EntityKey;

pub use bazel_models::{BazelArchitecture, BazelInput};
#[cfg(test)]
pub use bazel_models::{BazelEntityRef, BazelInputEntry};
pub(crate) use callback_models::template_argument_count;
pub use callback_models::{CallbackDeclarationIssue, CallbackIndex};
pub(crate) use class_diagram_models::id_leaf;
pub use class_diagram_models::{
    interface_in_scope, ClassDiagramInputs, ClassEntityIndex, InternalApiIndex,
    InternalApiInterface, PublicApiIndex,
};
pub use component_diagram_models::{
    ComponentDiagramArchitecture, ComponentDiagramInputs, ComponentRelationType, ComponentType,
    EndpointRole, EntityIdIndex, LogicComponent, LogicComponentExt, LogicRelation,
};
pub use sequence_diagram_models::{
    CallFlow, Environment, ObservedSequenceCall, SequenceDiagramIndex, SequenceDiagramInputs,
    SequenceParticipantInfo, GATE_LABEL,
};
pub use sequence_flow::Group;
pub(crate) use sequence_logic::call_label::CallLabel;
pub(crate) use sequence_refinement_models::{ordinary_arguments_match, template_arguments_match};
pub use sequence_refinement_models::{
    InteractionRef, Lifeline, SequenceRefinementIndex, WindowCall, ZoomEntry,
};
