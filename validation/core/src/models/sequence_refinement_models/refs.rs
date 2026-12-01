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

//! `ref over ... : arch-ref <diagram>` fragments: their text, the diagrams
//! they name and the `alt` cases that lack one.

use std::collections::HashSet;

use sequence_logic::{Block, CaseMerge, MessageKind, Node, SourceLocation};

use super::flatten::group_of;
use super::{InteractionRef, RefinementDiagram};

/// Keyword of a `ref over` text that names the refining diagram.
const ARCH_REF_KEYWORD: &str = "arch-ref";

/// `Some(name)` for `arch-ref <name>`, `Some(None)` for a malformed
/// `arch-ref` text, `None` for any other text.
pub(super) fn arch_ref_target(text: &str) -> Option<Option<String>> {
    let rest = text.trim().strip_prefix(ARCH_REF_KEYWORD)?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let mut words = rest.split_whitespace();
    Some(match (words.next(), words.next()) {
        (Some(name), None)
            if name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.')) =>
        {
            Some(name.to_string())
        }
        _ => None,
    })
}

fn is_arch_ref(node: &Node) -> bool {
    matches!(node, Node::Reference(reference)
        if reference.text.as_deref().and_then(arch_ref_target).is_some())
}

fn is_call(node: &Node) -> bool {
    matches!(node, Node::Interaction(interaction)
        if matches!(interaction.kind, MessageKind::SynchCall | MessageKind::AsynchCall))
}

fn contains(block: &Block, found: &impl Fn(&Node) -> bool) -> bool {
    block.items.iter().any(|node| {
        found(node)
            || group_of(node)
                .is_some_and(|group| group.cases.iter().any(|case| contains(case.block, found)))
    })
}

/// Cases of an `alt` that show calls without an `arch-ref` while another case
/// of the same `alt` holds one, with their context.
pub(super) fn collect_uncovered_cases(
    block: &Block,
    context: &mut Vec<String>,
    found: &mut Vec<(SourceLocation, Vec<String>)>,
) {
    for node in &block.items {
        let Some(group) = group_of(node) else {
            continue;
        };
        let refined: Vec<bool> = if group.merge == CaseMerge::OneOf {
            group
                .cases
                .iter()
                .map(|case| contains(case.block, &is_arch_ref))
                .collect()
        } else {
            Vec::new()
        };
        let any_refined = refined.contains(&true);
        for (position, case) in group.cases.iter().enumerate() {
            context.push(case.label.clone());
            if any_refined && !refined[position] && contains(case.block, &is_call) {
                found.push((case.source_location.clone(), context.clone()));
            }
            collect_uncovered_cases(case.block, context, found);
            context.pop();
        }
    }
}

/// Finds the diagrams each fragment names and whether it is on a cycle.
/// Returns per diagram the diagrams it refers to, directly or not, itself first.
pub(super) fn resolve_refs(
    diagrams: &[RefinementDiagram],
    refs: &mut [InteractionRef],
) -> Vec<Vec<usize>> {
    for fragment in refs.iter_mut() {
        if let Some(target) = &fragment.target_name {
            fragment.targets = diagrams
                .iter()
                .enumerate()
                .filter(|(_, diagram)| diagram.name == *target)
                .map(|(index, _)| index)
                .collect();
        }
    }
    let mut edges = vec![Vec::new(); diagrams.len()];
    for fragment in refs.iter() {
        if let [target] = fragment.targets[..] {
            edges[fragment.origin].push(target);
        }
    }
    let reachable: Vec<Vec<usize>> = (0..diagrams.len())
        .map(|root| {
            let mut found = vec![root];
            let mut seen = HashSet::from([root]);
            let mut position = 0;
            while let Some(&diagram) = found.get(position) {
                position += 1;
                for &target in &edges[diagram] {
                    if seen.insert(target) {
                        found.push(target);
                    }
                }
            }
            found
        })
        .collect();
    for fragment in refs.iter_mut() {
        if let [target] = fragment.targets[..] {
            fragment.in_cycle = reachable[target].contains(&fragment.origin);
        }
    }
    reachable
}
