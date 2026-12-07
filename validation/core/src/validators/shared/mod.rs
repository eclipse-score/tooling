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

//! Shared validator analysis and helper utilities.

mod bipartite_matching;
mod callback_bindings;
mod diagram_analysis;
mod helpers;
pub(in crate::validators) mod type_matching;

pub(in crate::validators) use bipartite_matching::{
    candidate_graph, covering_matching_with_unique_rows, nonempty_candidate_rows,
    unique_covering_matching, MatchingOutcome,
};
pub(in crate::validators) use callback_bindings::{
    collect_callback_bindings, diagram_starts, find_misplaced_registration, CallbackBinding,
    CallbackBindings,
};
pub(in crate::validators) use diagram_analysis::{
    build_container_units, build_observed_call_contexts, build_unit_bindings, match_element,
    ContainerUnits, ElementMatch, SequenceCallContext, UnitBindings, UnitInterfaces,
};
pub(in crate::validators) use helpers::{
    best_id_suggestion, best_string_suggestion, earliest_source_by_id, format_name_list,
    format_sequence_call, intersect_interfaces,
};
