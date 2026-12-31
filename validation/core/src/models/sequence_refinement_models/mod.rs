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

//! Refinement links between sequence diagrams.
//!
//! A call into an architecture element `C` (an entry) is refined by calls with
//! the same sender and method into a direct child of `C`, or by an expanded
//! call into `C`. A `ref over ... : arch-ref <diagram>` fragment is refined by
//! the named diagram. See `docs/specifications/sequence_refinement.md`.

mod flatten;
mod refs;
mod window;

use std::collections::{HashMap, HashSet};

use super::architecture_tree::ArchitectureTree;
use super::type_matching::type_descriptions_match;
use super::{CallLabel, ComponentDiagramArchitecture, SequenceDiagramIndex, GATE_LABEL};
use flatten::{flatten, Item};
use refs::{collect_uncovered_cases, resolve_refs};
use sequence_logic::{CaseMerge, ParticipantId, SequenceTree, SourceLocation};
use window::{window, Entry};

/// What a sequence participant stands for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Lifeline {
    /// Id of an architecture element (SEooC, component or unit).
    Element(String),
    /// An actor, an `<<external>>` participant (by uid) or a gate.
    Environment(String),
    /// A participant that is not exactly one architecture element.
    Unresolved(String),
}

impl Lifeline {
    pub fn label(&self) -> &str {
        match self {
            Lifeline::Element(label)
            | Lifeline::Environment(label)
            | Lifeline::Unresolved(label) => label,
        }
    }
}

/// A call inside the window of an entry.
#[derive(Clone, Debug)]
pub struct WindowCall {
    pub from: Lifeline,
    pub to: Lifeline,
    pub label: std::sync::Arc<super::CallLabel>,
    /// `->>`: the sender does not wait for a reply.
    pub asynchronous: bool,
    pub source_location: SourceLocation,
}

/// A call `sender -> container : method` from outside into an architecture
/// element, with the calls handled while the container works on it.
#[derive(Clone, Debug)]
pub struct ZoomEntry {
    pub diagram: String,
    /// Source path of the diagram file.
    pub source: Option<String>,
    pub sender: Lifeline,
    /// Id of the architecture element that receives the call.
    pub container: String,
    pub label: std::sync::Arc<super::CallLabel>,
    /// `->>`: needs no reply; without one the window runs to the end of the
    /// diagram.
    pub asynchronous: bool,
    pub source_location: SourceLocation,
    /// Calls between the entry and the end of its window.
    pub calls: Vec<WindowCall>,
    /// `arch-ref` fragments inside the window, as positions in `refs`.
    pub refs: Vec<usize>,
    /// The window ends with a reply to the sender or a `deactivate`.
    pub closed: bool,
    /// The call is the first call of its diagram. Only such a call can be the
    /// detail of another call.
    pub leads_diagram: bool,
    /// Enclosing groups, outermost first, e.g. `loop "for all fields"`.
    pub context: Vec<String>,
}

/// A `ref over <participants> : arch-ref <diagram>` fragment.
#[derive(Clone, Debug)]
pub struct InteractionRef {
    pub diagram: String,
    pub source: Option<String>,
    pub source_location: SourceLocation,
    pub participants: Vec<Lifeline>,
    /// Name of the referenced diagram; `None` if the text is malformed.
    pub target_name: Option<String>,
    /// Enclosing groups, outermost first.
    pub context: Vec<String>,
    /// Index of the diagram holding the fragment in `diagrams`.
    pub origin: usize,
    /// Indices of the diagrams named `target_name` in `diagrams`.
    pub targets: Vec<usize>,
    /// The referenced diagram refers back to `origin`, directly or not.
    pub in_cycle: bool,
}

/// A sequence diagram with all its calls.
#[derive(Clone, Debug)]
pub struct RefinementDiagram {
    pub name: String,
    pub source: Option<String>,
    pub calls: Vec<WindowCall>,
}

/// A case of an `alt` without `arch-ref` whose sibling case has one.
#[derive(Clone, Debug)]
pub struct UncoveredCase {
    pub diagram: String,
    pub source_location: SourceLocation,
    pub context: Vec<String>,
}

/// Entries of all sequence diagrams and the details that refine them.
pub struct SequenceRefinementIndex {
    tree: ArchitectureTree,
    pub entries: Vec<ZoomEntry>,
    /// Per entry: indices of its details, zoom and same-level.
    pub details: Vec<Vec<usize>>,
    /// Per entry: it is a zoom detail of another entry.
    pub is_detail: Vec<bool>,
    /// Per entry: indices of its zoom details.
    zoom_details: Vec<Vec<usize>>,
    /// Asynchronous entries that overlap another entry to the same receiver.
    pub overlapping_async: Vec<usize>,
    /// `score-window-end` references that end no asynchronous entry.
    pub invalid_async_boundaries: Vec<InvalidWindowEnd>,
    /// Sequence diagrams, each given once.
    pub diagrams: Vec<RefinementDiagram>,
    /// `arch-ref` fragments of all diagrams.
    pub refs: Vec<InteractionRef>,
    /// Per diagram: the diagrams it refers to by `arch-ref`, directly or not,
    /// itself first.
    pub reachable: Vec<Vec<usize>>,
    /// `alt` cases without `arch-ref` next to a case with one.
    pub uncovered_cases: Vec<UncoveredCase>,
}

/// A `score-window-end` reference that ends no asynchronous entry.
pub struct InvalidWindowEnd {
    pub diagram: String,
    pub source_location: SourceLocation,
}

/// An entry of one diagram, as needed to find overlapping asynchronous windows.
struct DiagramEntry {
    position: usize,
    /// Index of the call among the items of the diagram.
    start: usize,
    /// Index of the last window end of the entry among the items.
    end: Option<usize>,
    /// Indices of calls into the container made by elements the window called.
    callbacks: HashSet<usize>,
    /// The `alt` cases around the entry as (group, case) pairs.
    alternatives: Vec<(usize, usize)>,
}

/// The entries sit in different cases of the same `alt`.
fn exclusive(a: &[(usize, usize)], b: &[(usize, usize)]) -> bool {
    a.iter().any(|(group, case)| {
        b.iter()
            .any(|(other_group, other_case)| group == other_group && case != other_case)
    })
}

impl SequenceRefinementIndex {
    pub fn build(
        diagrams: &[SequenceTree],
        sequence: &SequenceDiagramIndex,
        architecture: &ComponentDiagramArchitecture,
    ) -> Self {
        let tree = ArchitectureTree::builder()
            .component_diagrams(architecture)
            .build();
        let lifeline = |participant: Option<&ParticipantId>| match participant {
            None => Lifeline::Environment(GATE_LABEL.to_string()),
            Some(uid) if is_environment(sequence, uid) => Lifeline::Environment(uid.to_string()),
            Some(uid) => match tree.resolve(uid) {
                Some(id) => Lifeline::Element(id.to_string()),
                None => Lifeline::Unresolved(uid.to_string()),
            },
        };

        let mut entries = Vec::new();
        let mut same_level_windows = Vec::new();
        let mut overlapping_async = Vec::new();
        let mut invalid_async_boundaries = Vec::new();
        let mut diagram_infos = Vec::new();
        let mut refs = Vec::new();
        let mut uncovered_cases = Vec::new();
        // The same file may come with several architectural designs.
        let mut seen: HashSet<(&str, &str)> = HashSet::new();
        for diagram in diagrams {
            let name = diagram.name.as_deref().unwrap_or_default();
            if let Some(source) = diagram.source.as_deref() {
                if !seen.insert((source, name)) {
                    continue;
                }
            }
            let mut items = Vec::new();
            flatten(&diagram.root, &lifeline, &mut items);
            let origin = diagram_infos.len();
            diagram_infos.push(RefinementDiagram {
                name: name.to_string(),
                source: diagram.source.clone(),
                calls: items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Call(call) => Some(call.clone()),
                        _ => None,
                    })
                    .collect(),
            });
            let mut cases = Vec::new();
            collect_uncovered_cases(&diagram.root, &mut Vec::new(), &mut cases);
            uncovered_cases.extend(cases.into_iter().map(|(source_location, context)| {
                UncoveredCase {
                    diagram: name.to_string(),
                    source_location,
                    context,
                }
            }));

            let mut enclosing: Vec<CaseMerge> = Vec::new();
            // Per open group: item index of its opening and the index of the current case.
            let mut open_cases: Vec<(usize, usize)> = Vec::new();
            let mut context: Vec<String> = Vec::new();
            let mut first_call = true;
            let mut diagram_entries = Vec::new();
            let mut used_boundaries = HashSet::new();
            // Item index and position in `refs` of each fragment of the diagram.
            let mut ref_items: Vec<(usize, usize)> = Vec::new();
            // Entry position and item indices of the fragments in its window.
            let mut window_refs: Vec<(usize, Vec<usize>)> = Vec::new();
            for (index, item) in items.iter().enumerate() {
                match item {
                    Item::Open(merge, label) => {
                        enclosing.push(*merge);
                        open_cases.push((index, 0));
                        context.push(label.clone());
                    }
                    Item::Case(label) => {
                        if let Some(last) = context.last_mut() {
                            last.clone_from(label);
                        }
                        if let Some(case) = open_cases.last_mut() {
                            case.1 += 1;
                        }
                    }
                    Item::Close => {
                        enclosing.pop();
                        open_cases.pop();
                        context.pop();
                    }
                    Item::ArchRef {
                        participants,
                        target_name,
                        source_location,
                    } => {
                        ref_items.push((index, refs.len()));
                        refs.push(InteractionRef {
                            diagram: name.to_string(),
                            source: diagram.source.clone(),
                            source_location: source_location.clone(),
                            participants: participants.clone(),
                            target_name: target_name.clone(),
                            context: context.clone(),
                            origin,
                            targets: Vec::new(),
                            in_cycle: false,
                        });
                    }
                    Item::Call(call) => {
                        let leads_diagram = std::mem::take(&mut first_call);
                        let Lifeline::Element(container) = &call.to else {
                            continue;
                        };
                        if within(&tree, &call.from, container) {
                            continue;
                        }
                        let entry = Entry {
                            diagram: name,
                            source: diagram.source.as_deref(),
                            call,
                            container,
                            leads_diagram,
                            context: &context,
                        };
                        let following = &items[index + 1..];
                        let normal = window(&tree, &entry, enclosing.clone(), following, false);
                        let (same_level, boundaries, callbacks) = if call.asynchronous {
                            let bounded = window(&tree, &entry, enclosing.clone(), following, true);
                            (bounded.entry, bounded.boundaries, bounded.callbacks)
                        } else {
                            (normal.entry.clone(), Vec::new(), Vec::new())
                        };
                        let absolute = |offset: &usize| index + 1 + offset;
                        used_boundaries.extend(boundaries.iter().map(absolute));
                        window_refs
                            .push((entries.len(), normal.refs.iter().map(absolute).collect()));
                        diagram_entries.push(DiagramEntry {
                            position: entries.len(),
                            start: index,
                            end: boundaries.iter().map(absolute).max(),
                            callbacks: callbacks.iter().map(absolute).collect(),
                            alternatives: enclosing
                                .iter()
                                .zip(&open_cases)
                                .filter(|(merge, _)| **merge == CaseMerge::OneOf)
                                .map(|(_, case)| *case)
                                .collect(),
                        });
                        entries.push(normal.entry);
                        same_level_windows.push(same_level);
                    }
                    _ => {}
                }
            }
            for (position, offsets) in window_refs {
                entries[position].refs = offsets
                    .iter()
                    .filter_map(|item| {
                        let found = ref_items.binary_search_by_key(item, |(index, _)| *index);
                        found.ok().map(|found| ref_items[found].1)
                    })
                    .collect();
            }
            for (position, item) in items.iter().enumerate() {
                if let Item::WindowEnd(_, source) = item {
                    if !used_boundaries.contains(&position) {
                        invalid_async_boundaries.push(InvalidWindowEnd {
                            diagram: name.to_string(),
                            source_location: source.clone(),
                        });
                    }
                }
            }
            for entry in &diagram_entries {
                let Some(end) = entry.end else {
                    continue;
                };
                let container = &entries[entry.position].container;
                let inside: Vec<&DiagramEntry> = diagram_entries
                    .iter()
                    .filter(|other| {
                        other.start > entry.start
                            && other.start <= end
                            && !entry.callbacks.contains(&other.start)
                            && entries[other.position].container == *container
                            && !exclusive(&entry.alternatives, &other.alternatives)
                    })
                    .collect();
                if inside.is_empty() {
                    continue;
                }
                overlapping_async.push(entry.position);
                overlapping_async.extend(
                    inside
                        .iter()
                        .filter(|other| entries[other.position].asynchronous)
                        .map(|other| other.position),
                );
            }
        }

        overlapping_async.sort_unstable();
        overlapping_async.dedup();
        let (details, zoom_details) =
            details_of(&tree, &entries, &same_level_windows, &overlapping_async);
        let mut is_detail = vec![false; entries.len()];
        for detail in zoom_details.iter().flatten() {
            is_detail[*detail] = true;
        }
        let reachable = resolve_refs(&diagram_infos, &mut refs);

        Self {
            tree,
            entries,
            details,
            is_detail,
            zoom_details,
            overlapping_async,
            invalid_async_boundaries,
            diagrams: diagram_infos,
            refs,
            reachable,
            uncovered_cases,
        }
    }

    /// The lifeline is `container` or one of its descendants.
    pub fn within(&self, lifeline: &Lifeline, container: &str) -> bool {
        within(&self.tree, lifeline, container)
    }

    /// The lifeline is the exit partner `partner` or inside it. An ancestor of
    /// `container` counts as itself only, else it would take in the siblings
    /// of `container`.
    pub fn within_partner(&self, lifeline: &Lifeline, partner: &str, container: &str) -> bool {
        if self.tree.is_inside(container, partner) {
            matches!(lifeline, Lifeline::Element(id) if id == partner)
        } else {
            within(&self.tree, lifeline, partner)
        }
    }

    /// The lifeline is a descendant of `container`.
    pub fn inside(&self, lifeline: &Lifeline, container: &str) -> bool {
        matches!(lifeline, Lifeline::Element(id) if self.tree.is_inside(id, container))
    }

    /// The entry refines or is refined by a zoom detail.
    pub fn is_zoom_active(&self, entry: usize) -> bool {
        self.is_detail[entry] || !self.zoom_details[entry].is_empty()
    }

    pub fn zoom_details(&self, entry: usize) -> &[usize] {
        &self.zoom_details[entry]
    }

    /// Calls of the window, and those of the diagrams that the `arch-ref`
    /// fragments in the window refer to. Only a zoom takes the latter into
    /// account; same-level matching looks at `entry.calls`.
    pub fn zoom_calls<'a>(&'a self, entry: &'a ZoomEntry) -> impl Iterator<Item = &'a WindowCall> {
        let referenced = entry
            .refs
            .iter()
            .filter_map(|&fragment| match self.refs[fragment].targets[..] {
                [target] => Some(target),
                _ => None,
            })
            .flat_map(|target| &self.reachable[target])
            .flat_map(|&diagram| &self.diagrams[diagram].calls);
        entry.calls.iter().chain(referenced)
    }

    /// Calls of the zoom window that leave the container for an architecture
    /// element outside of it or for the environment.
    pub fn exits<'a>(&'a self, entry: &'a ZoomEntry) -> impl Iterator<Item = &'a WindowCall> {
        self.zoom_calls(entry).filter(move |call| {
            within(&self.tree, &call.from, &entry.container)
                && match &call.to {
                    Lifeline::Environment(_) => true,
                    Lifeline::Element(id) => {
                        id != &entry.container && !self.tree.is_inside(id, &entry.container)
                    }
                    Lifeline::Unresolved(_) => false,
                }
        })
    }
}

/// Role of an entry window in same-level matching.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SameLevel {
    /// Closed window without calls from the container or its descendants.
    Overview,
    /// Closed window with such calls.
    Detail,
    /// Unclosed or overlapping window.
    Excluded,
}

fn same_level_role(
    tree: &ArchitectureTree,
    entry: &ZoomEntry,
    window: &ZoomEntry,
    overlapping: bool,
) -> SameLevel {
    if !window.closed || overlapping {
        SameLevel::Excluded
    } else if window
        .calls
        .iter()
        .any(|call| within(tree, &call.from, &entry.container))
    {
        SameLevel::Detail
    } else {
        SameLevel::Overview
    }
}

/// Find zoom and same-level details that lead a different diagram. Returns all
/// details and the zoom details per entry.
fn details_of(
    tree: &ArchitectureTree,
    entries: &[ZoomEntry],
    same_level_windows: &[ZoomEntry],
    overlapping_async: &[usize],
) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let roles: Vec<SameLevel> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            same_level_role(
                tree,
                entry,
                &same_level_windows[index],
                overlapping_async.binary_search(&index).is_ok(),
            )
        })
        .collect();

    let mut by_parent: HashMap<(&Lifeline, &str, &str), Vec<usize>> = HashMap::new();
    let mut by_receiver: HashMap<(&Lifeline, &str, &str, bool), Vec<usize>> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if !entry.leads_diagram {
            continue;
        }
        if let Some(parent) = tree.parent(&entry.container) {
            by_parent
                .entry((&entry.sender, &entry.label.method_name, parent))
                .or_default()
                .push(index);
        }
        if roles[index] == SameLevel::Detail
            && !entry.label.method_name.is_empty()
            && !matches!(&entry.sender, Lifeline::Unresolved(_))
        {
            by_receiver
                .entry((
                    &entry.sender,
                    &entry.label.method_name,
                    &entry.container,
                    entry.asynchronous,
                ))
                .or_default()
                .push(index);
        }
    }

    let pairs: Vec<_> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let zoom: Vec<usize> = by_parent
                .get(&(
                    &entry.sender,
                    entry.label.method_name.as_str(),
                    entry.container.as_str(),
                ))
                .into_iter()
                .flatten()
                .copied()
                .filter(|&detail| matches_detail(entry, &entries[detail]))
                .collect();
            let mut details = zoom.clone();
            if roles[index] == SameLevel::Overview {
                details.extend(
                    by_receiver
                        .get(&(
                            &entry.sender,
                            entry.label.method_name.as_str(),
                            entry.container.as_str(),
                            entry.asynchronous,
                        ))
                        .into_iter()
                        .flatten()
                        .copied()
                        .filter(|&detail| matches_detail(entry, &entries[detail])),
                );
            }
            (details, zoom)
        })
        .collect();
    pairs.into_iter().unzip()
}

fn same_diagram(a: &ZoomEntry, b: &ZoomEntry) -> bool {
    a.diagram == b.diagram && a.source == b.source
}

/// The detail is in another diagram and its arguments match the entry's.
fn matches_detail(entry: &ZoomEntry, detail: &ZoomEntry) -> bool {
    !same_diagram(entry, detail)
        && ordinary_arguments_match(&entry.label, &detail.label)
        && template_arguments_match(&entry.label, &detail.label)
}

pub(crate) fn template_arguments_match(overview: &CallLabel, detail: &CallLabel) -> bool {
    let overview = &overview.template_arguments;
    let detail = &detail.template_arguments;
    overview.len() == detail.len()
        && overview
            .iter()
            .zip(detail)
            .all(|(a, b)| type_descriptions_match(a, b))
}

pub(crate) fn ordinary_arguments_match(overview: &CallLabel, detail: &CallLabel) -> bool {
    let overview = &overview.arguments;
    let detail = &detail.arguments;
    overview.len() == detail.len()
        && overview
            .iter()
            .zip(detail)
            .all(|(a, b)| type_descriptions_match(a, b))
}

fn is_environment(sequence: &SequenceDiagramIndex, uid: &str) -> bool {
    sequence
        .participants()
        .get(uid)
        .is_some_and(|info| info.environment.is_some())
}

fn within(tree: &ArchitectureTree, lifeline: &Lifeline, container: &str) -> bool {
    matches!(lifeline, Lifeline::Element(id) if id == container || tree.is_inside(id, container))
}

#[cfg(test)]
mod argument_tests {
    use super::ordinary_arguments_match;
    use parser_core::call_label_parser::parse_call_label;

    #[test]
    fn structured_arguments_use_shared_type_matching() {
        let short = parse_call_label("Create(Box<int>)").unwrap();
        let long = parse_call_label("Create(Box<int, long>)").unwrap();
        assert!(ordinary_arguments_match(&short, &long));
        assert!(!ordinary_arguments_match(&long, &short));

        let short = parse_call_label("Create(value)").unwrap();
        let long = parse_call_label("Create(ns::value)").unwrap();
        assert!(ordinary_arguments_match(&short, &long));
        assert!(!ordinary_arguments_match(&long, &short));
    }
}
