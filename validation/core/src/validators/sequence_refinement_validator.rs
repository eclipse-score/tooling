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

//! Validation of sequence refinement windows, zoom boundaries and `arch-ref`
//! fragments.

use crate::Finding;
use std::collections::HashSet;

use super::shared::format_sequence_call;
use crate::models::{
    ordinary_arguments_match, template_arguments_match, CallLabel, InteractionRef, Lifeline,
    SequenceRefinementIndex, WindowCall, ZoomEntry,
};
use crate::results::{ErrorBuilder, ErrorCategory};
use crate::ValidationResult;

/// Findings of the refinement check and which refinements they rule out.
#[derive(Default)]
pub struct RefinementCheck {
    pub result: ValidationResult,
    /// `(entry, detail)` that a finding rules out.
    rejected: HashSet<(usize, usize)>,
    /// `arch-ref` fragments (positions in `refs`) that a finding rules out.
    rejected_refs: HashSet<usize>,
}

impl RefinementCheck {
    /// The detail passes the check of the entry it refines. A zoom detail needs
    /// closed windows, no missing exit of the entry and the boundary kept; a
    /// same-level detail is not affected by zoom findings.
    pub fn accepts(&self, entry: usize, detail: usize) -> bool {
        !self.rejected.contains(&(entry, detail))
    }

    /// The `arch-ref` fragment names one diagram and passes its checks.
    pub fn accepts_ref(&self, fragment: usize) -> bool {
        !self.rejected_refs.contains(&fragment)
    }
}

pub fn validate_sequence_refinement(index: &SequenceRefinementIndex) -> ValidationResult {
    check_sequence_refinement(index).result
}

/// A call without a detail is not checked. For each zoom detail of a call into
/// `C`:
/// - its lifelines are inside `C`, the sender, an exit partner (or an element it
///   calls) or environment;
/// - together, the details of a call keep every exit of `C`.
///
/// Synchronous zoom windows must close. Same-level links require closed or
/// explicitly bounded windows and do not introduce closure findings.
pub fn check_sequence_refinement(index: &SequenceRefinementIndex) -> RefinementCheck {
    let mut check = RefinementCheck::default();

    for &position in &index.overlapping_async {
        check
            .result
            .add_failure(overlapping_async_error(&index.entries[position]));
    }
    for invalid in &index.invalid_async_boundaries {
        let (source_file, source_line) = invalid.source_location.display();
        check.result.add_failure(
            ErrorBuilder::new("sequence-refinement.unmatched-window-end")
                .category(ErrorCategory::Design)
                .at(&invalid.source_location)
                .title("asynchronous window end does not match an open entry".to_string())
                .field("finding", "SameLevelAsyncWindowEndInvalid")
                .field("sequence diagram", format!("\"{}\"", invalid.diagram))
                .field("sequence source file", format!("\"{source_file}\""))
                .field("sequence source line", source_line.to_string())
                .fix("use `ref over <receiver> : score-window-end` after an asynchronous entry to that receiver")
                .build(),
        );
    }

    let mut unclosed = HashSet::new();
    let mut exit_missing = HashSet::new();
    for (position, entry) in index.entries.iter().enumerate() {
        if index.is_zoom_active(position) && !entry.closed && !entry.asynchronous {
            check.result.add_failure(window_not_closed_error(entry));
            unclosed.insert(position);
        }

        let details = index.zoom_details(position);
        if details.is_empty() {
            continue;
        }

        let exits: Vec<&WindowCall> = index.exits(entry).collect();
        for &detail in details {
            if !check_lifelines(
                index,
                entry,
                &index.entries[detail],
                &exits,
                &mut check.result,
            ) {
                check.rejected.insert((position, detail));
            }
        }

        let mut reported = Vec::new();
        for exit in exits {
            let identity = (
                &exit.to,
                &exit.label.method_name,
                &exit.label.template_arguments,
                &exit.label.arguments,
            );
            if reported.contains(&identity) {
                continue;
            }
            reported.push(identity);
            if !details
                .iter()
                .any(|&detail| covers(index, entry, &index.entries[detail], exit))
            {
                check
                    .result
                    .add_failure(exit_missing_error(entry, exit, details, index));
                exit_missing.insert(position);
            }
        }
    }

    check_interaction_refs(index, &mut check);

    for position in 0..index.entries.len() {
        for &detail in index.zoom_details(position) {
            if unclosed.contains(&position)
                || unclosed.contains(&detail)
                || exit_missing.contains(&position)
            {
                check.rejected.insert((position, detail));
            }
        }
    }

    check
}

/// Each `arch-ref` names exactly one diagram, not on a cycle, whose elements
/// and those of the diagrams it refers to are inside the fragment's
/// participants. An `alt` case next to a refined
/// case shows its calls through an `arch-ref` too.
fn check_interaction_refs(index: &SequenceRefinementIndex, check: &mut RefinementCheck) {
    for (position, fragment) in index.refs.iter().enumerate() {
        let error = match (&fragment.target_name, &fragment.targets[..]) {
            (None, _) => Some(
                ref_error(fragment, "sequence-refinement.invalid-ref", "InteractionRefInvalid")
                    .title("`arch-ref` fragment does not name one diagram".to_string())
                    .fix("write `ref over <participants> : arch-ref <diagram name>` with the `@startuml` name of the refining diagram")
                    .build(),
            ),
            (Some(target), []) => Some(
                ref_error(fragment, "sequence-refinement.missing-ref-target", "InteractionRefTargetMissing")
                    .title(format!("`arch-ref` names unknown sequence diagram \"{target}\""))
                    .fix(format!("add a sequence diagram `@startuml {target}` to the architectural design, or name an existing one"))
                    .build(),
            ),
            (Some(target), [_, _, ..]) => Some(
                ref_error(fragment, "sequence-refinement.ambiguous-ref-target", "InteractionRefTargetAmbiguous")
                    .title(format!("`arch-ref` name \"{target}\" matches several sequence diagrams"))
                    .fix(format!("give only one sequence diagram the name \"{target}\""))
                    .build(),
            ),
            (Some(target), [_]) if fragment.in_cycle => Some(
                ref_error(fragment, "sequence-refinement.ref-cycle", "InteractionRefCycle")
                    .title(format!(
                        "`arch-ref` to \"{target}\" refers back to \"{}\"",
                        fragment.diagram
                    ))
                    .fix("remove the `arch-ref` that closes the cycle")
                    .build(),
            ),
            (Some(_), [_]) => None,
        };
        if let Some(error) = error {
            check.result.add_failure(error);
            check.rejected_refs.insert(position);
            continue;
        }
        let mut reported = HashSet::new();
        for &diagram in &index.reachable[fragment.targets[0]] {
            let target = &index.diagrams[diagram];
            for call in &target.calls {
                for lifeline in [&call.from, &call.to] {
                    let Lifeline::Element(id) = lifeline else {
                        continue;
                    };
                    let covered = fragment.participants.iter().any(|participant| {
                        matches!(participant, Lifeline::Element(boundary) if index.within(lifeline, boundary))
                    });
                    if covered || !reported.insert((diagram, id)) {
                        continue;
                    }
                    let (source_file, source_line) = call.source_location.display();
                    check.result.add_failure(
                        ref_error(fragment, "sequence-refinement.participant-outside-ref", "InteractionRefParticipantOutsideBoundary")
                            .title(format!(
                                "participant \"{id}\" of \"{}\" is not inside the participants of its `arch-ref`",
                                target.name
                            ))
                            .field("detail diagram", format!("\"{}\"", target.name))
                            .field("detail source file", format!("\"{source_file}\""))
                            .field("detail source line", source_line.to_string())
                            .at(&call.source_location)
                            .fix(format!(
                                "add \"{id}\" or an element containing it to `ref over`, or remove it from \"{}\"",
                                target.name
                            ))
                            .build(),
                    );
                    check.rejected_refs.insert(position);
                }
            }
        }
    }

    for uncovered in &index.uncovered_cases {
        let (source_file, source_line) = uncovered.source_location.display();
        check.result.add_failure(
            with_context(
                ErrorBuilder::new("sequence-refinement.uncovered-case")
                    .category(ErrorCategory::Design)
                    .at(&uncovered.source_location)
                    .title(
                        "`alt` case shows calls without `arch-ref` while another case has one"
                            .to_string(),
                    )
                    .field("finding", "InteractionRefCaseUncovered")
                    .field("sequence diagram", format!("\"{}\"", uncovered.diagram))
                    .field("sequence source file", format!("\"{source_file}\""))
                    .field("sequence source line", source_line.to_string()),
                &uncovered.context,
            )
            .fix("refine this case with its own `ref over <participants> : arch-ref <diagram>`, or show all cases in one diagram")
            .build(),
        );
    }
}

fn ref_error(fragment: &InteractionRef, rule: &'static str, finding: &str) -> ErrorBuilder {
    let (source_file, source_line) = fragment.source_location.display();
    with_context(
        ErrorBuilder::new(rule)
            .category(ErrorCategory::Design)
            .at(&fragment.source_location)
            .field("finding", finding)
            .field("sequence diagram", format!("\"{}\"", fragment.diagram))
            .field("sequence source file", format!("\"{source_file}\""))
            .field("sequence source line", source_line.to_string()),
        &fragment.context,
    )
}

/// Adds the enclosing groups, if any, as `sequence context`.
fn with_context(builder: ErrorBuilder, context: &[String]) -> ErrorBuilder {
    with_context_field(builder, "sequence context", context)
}

fn with_context_field(builder: ErrorBuilder, name: &str, context: &[String]) -> ErrorBuilder {
    if context.is_empty() {
        builder
    } else {
        builder.field(name, context.join(" > "))
    }
}

fn overlapping_async_error(entry: &ZoomEntry) -> Finding {
    let (source_file, source_line) = entry.source_location.display();
    let builder = ErrorBuilder::new("sequence-refinement.overlapping-async-window")
        .category(ErrorCategory::Design)
        .at(&entry.source_location)
        .title(format!(
            "asynchronous sequence call {} overlaps another entry to the same receiver",
            describe(entry)
        ))
        .field("finding", "SameLevelAsyncWindowOverlap")
        .field("sequence diagram", diagram_name(entry))
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string());
    with_context(builder, &entry.context)
        .fix("end each asynchronous window with `ref over <receiver> : score-window-end` before another call into that receiver")
        .build()
}

/// `false` if the detail has a participant outside the boundary of `entry`.
fn check_lifelines(
    index: &SequenceRefinementIndex,
    entry: &ZoomEntry,
    detail: &ZoomEntry,
    exits: &[&WindowCall],
    result: &mut ValidationResult,
) -> bool {
    let mut partners: Vec<String> = exits
        .iter()
        .filter_map(|exit| match &exit.to {
            Lifeline::Element(partner) => Some(partner.clone()),
            Lifeline::Environment(_) | Lifeline::Unresolved(_) => None,
        })
        .collect();
    extend_with_downstream(index, entry, detail, &mut partners);

    let allowed = |id: &str| {
        let lifeline = Lifeline::Element(id.to_string());
        index.inside(&lifeline, &entry.container)
            || lifeline == entry.sender
            || partners
                .iter()
                .any(|p| index.within_partner(&lifeline, p, &entry.container))
    };

    let mut reported = HashSet::new();
    for call in index.zoom_calls(detail) {
        for lifeline in [&call.from, &call.to] {
            let Lifeline::Element(id) = lifeline else {
                continue;
            };
            if *id == entry.container {
                if reported.insert(id) {
                    result.add_failure(container_in_detail_error(entry, detail, call));
                }
                continue;
            }
            if allowed(id) || !reported.insert(id) {
                continue;
            }
            result.add_failure(outside_container_error(entry, detail, id, call));
        }
    }
    reported.is_empty()
}

/// Adds the elements outside the container that the detail reaches through
/// calls made by an exit partner (or an element inside one), transitively.
fn extend_with_downstream(
    index: &SequenceRefinementIndex,
    entry: &ZoomEntry,
    detail: &ZoomEntry,
    partners: &mut Vec<String>,
) {
    let within_partner = |partners: &[String], lifeline: &Lifeline| {
        partners
            .iter()
            .any(|p| index.within_partner(lifeline, p, &entry.container))
    };
    loop {
        let reached = index.zoom_calls(detail).find_map(|call| {
            let Lifeline::Element(callee) = &call.to else {
                return None;
            };
            let from_partner = within_partner(partners, &call.from);
            let known = within_partner(partners, &call.to);
            let outside = *callee != entry.container
                && !index.inside(&call.to, &entry.container)
                && call.to != entry.sender;
            (from_partner && outside && !known).then(|| callee.clone())
        });
        match reached {
            Some(callee) => partners.push(callee),
            None => break,
        }
    }
}

/// Some call of the detail leaves the container like `exit` does.
fn covers(
    index: &SequenceRefinementIndex,
    entry: &ZoomEntry,
    detail: &ZoomEntry,
    exit: &WindowCall,
) -> bool {
    index.zoom_calls(detail).any(|call| {
        call.label.method_name == exit.label.method_name
            && template_arguments_match(&exit.label, &call.label)
            && ordinary_arguments_match(&exit.label, &call.label)
            && index.within(&call.from, &entry.container)
            && match (&exit.to, &call.to) {
                (Lifeline::Environment(wanted), Lifeline::Environment(found)) => wanted == found,
                (Lifeline::Element(partner), found) => {
                    index.within_partner(found, partner, &entry.container)
                }
                _ => false,
            }
    })
}

fn describe(entry: &ZoomEntry) -> String {
    format_sequence_call(
        entry.sender.label(),
        &entry.container,
        &entry.label.method_name,
    )
}

fn diagram_name(entry: &ZoomEntry) -> String {
    format!("\"{}\"", entry.diagram)
}

fn outside_container_error(
    entry: &ZoomEntry,
    detail: &ZoomEntry,
    id: &str,
    call: &WindowCall,
) -> Finding {
    let (source_file, source_line) = call.source_location.display();
    let container = &entry.container;

    ErrorBuilder::new("sequence-refinement.participant-outside-container")
        .category(ErrorCategory::Design)
        .at(&call.source_location)
        .title(format!(
            "participant \"{id}\" in the detail of sequence call {} is not inside \"{container}\"",
            describe(entry)
        ))
        .field("finding", "ZoomParticipantOutsideContainer")
        .field("overview call", describe(entry))
        .field("detail diagram", diagram_name(detail))
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string())
        .fix(format!(
            "show the call to \"{id}\" as an exit of \"{container}\" in the overview, call it from an exit partner, or use participants inside \"{container}\" only"
        ))
        .build()
}

fn container_in_detail_error(entry: &ZoomEntry, detail: &ZoomEntry, call: &WindowCall) -> Finding {
    let (source_file, source_line) = call.source_location.display();
    let container = &entry.container;

    ErrorBuilder::new("sequence-refinement.container-in-detail")
        .category(ErrorCategory::Design)
        .at(&call.source_location)
        .title(format!(
            "the detail of sequence call {} shows the refined element \"{container}\" itself",
            describe(entry)
        ))
        .field("finding", "ZoomContainerInDetail")
        .field("overview call", describe(entry))
        .field("detail diagram", diagram_name(detail))
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string())
        .fix(format!(
            "show only the children of \"{container}\" in the detail; calls to \"{container}\" belong to the overview"
        ))
        .build()
}

fn exit_missing_error(
    entry: &ZoomEntry,
    exit: &WindowCall,
    details: &[usize],
    index: &SequenceRefinementIndex,
) -> Finding {
    let (source_file, source_line) = exit.source_location.display();
    let method = exit_method(&exit.label);
    let exit_call = format_sequence_call(exit.from.label(), exit.to.label(), &method);
    let detail_diagrams = details
        .iter()
        .map(|&detail| diagram_name(&index.entries[detail]))
        .collect::<Vec<_>>()
        .join(", ");

    let builder = ErrorBuilder::new("sequence-refinement.missing-exit")
        .category(ErrorCategory::Design)
        .at(&exit.source_location)
        .title(format!(
            "call {exit_call} of the overview has no counterpart in any detail of sequence call {}",
            describe(entry)
        ))
        .field("finding", "ZoomExitMissing")
        .field("overview call", describe(entry));
    with_context_field(builder, "overview context", &entry.context)
        .field("missing exit", exit_call)
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string())
        .field("detail diagrams", detail_diagrams.clone())
        .fix(format!(
            "add a call \"{}\" from an element inside \"{}\" to one of the detail diagrams ({detail_diagrams}), or remove it from the overview",
            method, entry.container
        ))
        .build()
}

fn exit_method(label: &CallLabel) -> String {
    let items = &label.template_arguments;
    let mut method = label.method_name.clone();
    if !items.is_empty() {
        let arguments = items
            .iter()
            .map(|argument| argument.raw_text.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        method.push_str(&format!("<{arguments}>"));
    }
    if !label.arguments.is_empty() {
        let arguments = label
            .arguments
            .iter()
            .map(|argument| argument.raw_text.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        method.push_str(&format!("({arguments})"));
    }
    method
}

fn window_not_closed_error(entry: &ZoomEntry) -> Finding {
    let (source_file, source_line) = entry.source_location.display();

    let builder = ErrorBuilder::new("sequence-refinement.unclosed-window")
        .category(ErrorCategory::Design)
        .at(&entry.source_location)
        .title(format!(
            "sequence call {} is refined but never replied to or deactivated",
            describe(entry)
        ))
        .field("finding", "ZoomWindowNotClosed")
        .field("sequence diagram", diagram_name(entry))
        .field("sequence source file", format!("\"{source_file}\""))
        .field("sequence source line", source_line.to_string());
    with_context(builder, &entry.context)
        .fix(format!(
            "reply to \"{}\" with `-->`, or `deactivate` \"{}\", or make the call asynchronous (`->>`); a `return` replies only after a call with `++` or an `activate` (`autoactivate` is ignored)",
            entry.sender.label(),
            entry.container
        ))
        .build()
}

#[cfg(test)]
#[path = "test/sequence_refinement_validator_test.rs"]
mod tests;
