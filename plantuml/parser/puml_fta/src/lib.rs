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

//! Fault-Tree-Analysis (FTA) model and emitters.
//!
//! Consumes the procedure parser's [`ProcedureFile`] (the stream of
//! `$FailureMode(...)` / `$RootCause(...)` / gate macro calls produced after
//! `fta_metamodel.puml` has been inlined) and turns it into the generated
//! `RootCause` TRLC records (`fta_events.trlc`, see [`render_trlc_stub`]).

use diagnostics::{Finding, SourceLocation, ToFinding};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use log::warn;
use procedure_preprocessor::{Arg, MacroCallDef, ProcedureFile, Statement};
use puml_utils::{render_trlc_file, TrlcRecord, TrlcValue};
use serde::Serialize;

/// Procedure macro names recognised in an FTA diagram.
const FAILURE_MODE: &str = "$FailureMode";
const INTERMEDIATE_EVENT: &str = "$IntermediateEvent";
const ROOT_CAUSE: &str = "$RootCause";
const AND_GATE: &str = "$AndGate";
const OR_GATE: &str = "$OrGate";
const TRANSFER_IN_GATE: &str = "$TransferInGate";
const TRANSFER_OUT_EVENT: &str = "$TransferOutEvent";

/// The kind of a node in a fault tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum NodeKind {
    /// `$FailureMode` — the root of the tree; covers one or more failure modes.
    FailureMode,
    /// `$IntermediateEvent` — a named intermediate node.
    IntermediateEvent,
    /// `$TransferOutEvent` — the root of a reusable partial tree.
    TransferOut,
    /// `$RootCause` — a leaf root cause / control measure.
    RootCause,
    /// `$AndGate`, `$OrGate`, `$TransferInGate` — a logic gate.  Use
    /// [`FtaNode::gate_kind`] to distinguish which one.
    Gate,
}

/// Which specific gate macro produced a [`NodeKind::Gate`] node.
///
/// `NodeKind::Gate` alone does not distinguish an internal `$AndGate`/`$OrGate`
/// from a `$TransferInGate` (which links to another fault tree's failure mode).
/// Consumers that need that distinction must match on this
/// field rather than guessing from the node's `alias` shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GateKind {
    And,
    Or,
    /// Transfers to a failure mode or reusable event.
    TransferIn,
}

/// One node of a fault tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FtaNode {
    pub kind: NodeKind,
    /// Human readable display name, if shown.
    pub name: Option<String>,
    /// Alias / identifier.  For a failure mode this is always the same as the
    /// first entry of `failure_modes` (a TRLC fully-qualified name); for a
    /// root cause it is a plain TRLC identifier.
    pub alias: String,
    /// Alias of the parent node this node connects upward to; absent for roots.
    pub connection: Option<String>,
    /// `Some` only when `kind == NodeKind::Gate`; identifies which gate macro
    /// produced this node. `None` for all other kinds.
    pub gate_kind: Option<GateKind>,
    /// Explicit destination of a four-argument transfer.
    pub transfer_target: Option<String>,
    /// `NodeKind::FailureMode` only: TRLC fully-qualified names of the failure
    /// modes this failure mode covers.  Empty for every other kind.
    pub failure_modes: Vec<String>,
    /// 1-based line of the macro call in its source diagram.
    /// `None` when the line is unavailable (e.g. synthesised nodes in tests).
    pub line: Option<usize>,
}

/// A fully parsed fault tree for a single diagram.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FtaModel {
    pub nodes: Vec<FtaNode>,
}

/// A root cause as seen in one fault tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRootCause {
    /// TRLC identifier (the `$RootCause` alias).
    pub name: String,
    pub title: String,
    /// Basename of the diagram holding the `$RootCause` call.
    pub diagram: String,
    /// Source line of the `$RootCause` call in `diagram`.
    pub line: usize,
}

/// A `$TransferInGate` of one fault tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeTransfer {
    /// Failure mode, `FailureMode.EventAlias`, or transfer-out alias the gate
    /// transfers to.
    pub target: String,
    /// The gate's own alias: the PlantUML shape name, unique per diagram for
    /// the four-argument form and equal to `target` for the two-argument form.
    pub alias: String,
    /// Display label of the four-argument form; `None` for the two-argument form.
    pub label: Option<String>,
    /// Source line of the `$TransferInGate` call.
    pub line: usize,
}

/// One fault tree: a `$FailureMode` call plus the root causes reachable from
/// it.  Produced per diagram by [`FtaModel::fault_trees`] with its own root
/// causes only; [`merge_root_causes`] adds the root causes of every tree it
/// transfers into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultTree {
    /// Basename of the source `.puml` diagram.
    pub diagram: String,
    /// TRLC fully-qualified names of the failure modes the top node covers.
    pub failure_modes: Vec<String>,
    pub root_causes: Vec<TreeRootCause>,
    pub transfers: Vec<TreeTransfer>,
    /// A subtree with a transfer address instead of its own failure modes.
    pub subtree: Option<Subtree>,
    /// Alias of the tree's root node in its diagram.
    pub root_alias: String,
    /// Display name of the root node; empty when it has none.
    pub title: String,
    /// Source line of the root node.
    pub line: usize,
}

/// The transfer destination a [`FaultTree`] stands for when it is not a
/// failure-mode tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtree {
    /// Names a `$TransferInGate` target can use: `FailureMode.EventAlias` for
    /// each failure mode of the enclosing tree, or the `$TransferOutEvent` alias.
    addresses: Vec<String>,
    /// A `$TransferOutEvent` root (reachable only by transfer) rather than an
    /// intermediate event of a failure-mode tree.
    standalone: bool,
}

/// One generated `RootCause` TRLC record (see [`render_trlc_stub`]), merged
/// across every fault tree of an `fta_package` by [`merge_root_causes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCauseStub {
    /// TRLC record name within the generated `fta_package`.
    pub name: String,
    pub title: String,
    /// Basename of the first source `.puml` diagram using this root cause.
    pub diagram: String,
    /// Source line in `diagram`.
    pub line: usize,
    /// Fully-qualified names of the failure modes of every tree the root cause
    /// hangs under (order-preserving, de-duplicated).
    pub failure_modes: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FtaError {
    #[error("FTA macro {macro_name} at line {line} requires at least {expected} argument(s)")]
    MissingArgs {
        macro_name: String,
        line: usize,
        expected: usize,
    },
    #[error(
        "FTA macro {macro_name} at line {line} expected a string argument at position {index}"
    )]
    NonStringArg {
        macro_name: String,
        line: usize,
        index: usize,
    },
    #[error(
        "FTA macro $FailureMode at line {line}: failure mode {fm_fqn:?} is not a valid TRLC \
         fully-qualified name (expected 'Package.Name')"
    )]
    InvalidFailureModeFqn { line: usize, fm_fqn: String },
    #[error(
        "FTA macro $TransferInGate at line {line}: alias {alias:?} is not a valid TRLC \
         fully-qualified name (expected the 'Package.Name' of a failure mode of the fault tree \
         to transfer into)"
    )]
    InvalidTransferInAlias { line: usize, alias: String },
    #[error("FTA macro {macro_name} at line {line}: {message}")]
    InvalidTransferSyntax {
        macro_name: String,
        line: usize,
        message: String,
    },
    #[error("FTA {diagram}:{line}: duplicate local $TransferInGate alias {alias:?}")]
    DuplicateTransferAlias {
        diagram: String,
        line: usize,
        alias: String,
    },
    #[error(
        "FTA {diagram}:{line}: $TransferInGate {alias:?} label {label:?} does not match \
         destination label {expected:?}"
    )]
    TransferLabelMismatch {
        diagram: String,
        line: usize,
        alias: String,
        label: String,
        expected: String,
    },
    #[error(
        "FTA {diagram}:{line}: duplicate $TransferOutEvent {alias:?}; first defined in \
         {first_diagram}:{first_line}"
    )]
    DuplicateTransferOut {
        diagram: String,
        line: usize,
        alias: String,
        first_diagram: String,
        first_line: usize,
    },
    #[error(
        "FTA {diagram}:{line}: $TransferOutEvent {alias:?} is not reached by any failure mode \
         [check mode]"
    )]
    UnreachableTransferOut {
        diagram: String,
        line: usize,
        alias: String,
    },
    #[error(
        "FTA {diagram}:{line}: $RootCause alias {alias:?} must be a plain TRLC identifier -- \
         dotted 'Package.Name' aliases are no longer supported for root causes"
    )]
    InvalidRootCauseAlias {
        diagram: String,
        line: usize,
        alias: String,
    },
    #[error(
        "FTA {diagram}:{line}: $TransferInGate {alias:?} has the same alias as another node of \
         the diagram (e.g. the first failure mode of a $FailureMode), so PlantUML would draw both \
         as one shape; use a unique gate alias (four-argument form), or transfer into another \
         failure mode of that tree ($FailureMode fm2..fm8) or move that tree into its own diagram"
    )]
    TransferAliasCollision {
        diagram: String,
        line: usize,
        alias: String,
    },
    #[error(
        "FTA {diagram}:{line}: $TransferInGate {target:?} does not name a failure mode or \
         reusable event in the diagrams of this safety analysis"
    )]
    UnknownTransferTarget {
        diagram: String,
        line: usize,
        target: String,
    },
    #[error(
        "FTA {diagram}:{line}: $TransferInGate {target:?} is ambiguous; it matches \
         several destination nodes ({owners})"
    )]
    AmbiguousTransferTarget {
        diagram: String,
        line: usize,
        target: String,
        owners: String,
    },
    #[error(
        "FTA {diagram}:{line}: duplicate alias {alias:?} (first defined at line {first_line}) \
         [check mode]"
    )]
    DuplicateAlias {
        diagram: String,
        line: usize,
        first_line: usize,
        alias: String,
    },
    #[error(
        "FTA {diagram}:{line}: $RootCause {alias:?} does not connect to any failure mode \
         or transfer-out event [check mode]"
    )]
    DanglingRootCause {
        diagram: String,
        line: usize,
        alias: String,
    },
    #[error(
        "FTA {diagram}:{line}: $TransferInGate {alias:?} does not connect to any failure mode \
         or transfer-out event [check mode]"
    )]
    DanglingTransferGate {
        diagram: String,
        line: usize,
        alias: String,
    },
    #[error(
        "FTA $TransferInGate cycle (destination alias, diagram:line of its transferring gate): {cycle}"
    )]
    TransferCycle {
        cycle: String,
        /// Diagram and line of each transferring gate of the cycle.
        places: Vec<(String, usize)>,
    },
    #[error("{}", join_errors(.0))]
    Multiple(Vec<FtaError>),
    #[error(
        "FTA root cause {:?} has a different title in {}:{} ({:?}) than in {}:{} ({:?}); use the \
         same title everywhere the same root cause is referenced",
        .0.name, .0.first_diagram, .0.first_line, .0.first_title,
        .0.second_diagram, .0.second_line, .0.second_title
    )]
    RootCauseTitleMismatch(Box<TitleMismatch>),
}

/// A root cause that carries a different title in two places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleMismatch {
    pub name: String,
    pub first_diagram: String,
    pub first_line: usize,
    pub first_title: String,
    pub second_diagram: String,
    pub second_line: usize,
    pub second_title: String,
}

fn join_errors(errors: &[FtaError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

impl ToFinding for FtaError {
    fn to_finding(&self) -> Finding {
        let at = |file: &str, line: usize| {
            SourceLocation::new(file, u32::try_from(line).unwrap_or_default())
        };
        // Without a diagram name, `Finding::in_file` names the file.
        let (rule, places) = match self {
            Self::MissingArgs { line, .. } => ("fta.missing-argument", vec![at("", *line)]),
            Self::NonStringArg { line, .. } => ("fta.non-string-argument", vec![at("", *line)]),
            Self::InvalidFailureModeFqn { line, .. } => {
                ("fta.invalid-failure-mode-name", vec![at("", *line)])
            }
            Self::InvalidTransferInAlias { line, .. } => {
                ("fta.invalid-transfer-alias", vec![at("", *line)])
            }
            Self::InvalidTransferSyntax { line, .. } => {
                ("fta.invalid-transfer-syntax", vec![at("", *line)])
            }
            Self::DuplicateTransferAlias { diagram, line, .. } => {
                ("fta.duplicate-transfer-alias", vec![at(diagram, *line)])
            }
            Self::TransferLabelMismatch { diagram, line, .. } => {
                ("fta.transfer-label-mismatch", vec![at(diagram, *line)])
            }
            Self::DuplicateTransferOut {
                diagram,
                line,
                first_diagram,
                first_line,
                ..
            } => (
                "fta.duplicate-transfer-out",
                vec![at(diagram, *line), at(first_diagram, *first_line)],
            ),
            Self::UnreachableTransferOut { diagram, line, .. } => {
                ("fta.unreachable-transfer-out", vec![at(diagram, *line)])
            }
            Self::InvalidRootCauseAlias { diagram, line, .. } => {
                ("fta.invalid-root-cause-alias", vec![at(diagram, *line)])
            }
            Self::TransferAliasCollision { diagram, line, .. } => {
                ("fta.transfer-alias-collision", vec![at(diagram, *line)])
            }
            Self::UnknownTransferTarget { diagram, line, .. } => {
                ("fta.unknown-transfer-target", vec![at(diagram, *line)])
            }
            Self::AmbiguousTransferTarget { diagram, line, .. } => {
                ("fta.ambiguous-transfer-target", vec![at(diagram, *line)])
            }
            Self::DuplicateAlias { diagram, line, .. } => {
                ("fta.duplicate-alias", vec![at(diagram, *line)])
            }
            Self::DanglingRootCause { diagram, line, .. } => {
                ("fta.dangling-root-cause", vec![at(diagram, *line)])
            }
            Self::DanglingTransferGate { diagram, line, .. } => {
                ("fta.dangling-transfer-gate", vec![at(diagram, *line)])
            }
            Self::TransferCycle { places, .. } => (
                "fta.transfer-cycle",
                places
                    .iter()
                    .map(|(diagram, line)| at(diagram, *line))
                    .collect(),
            ),
            Self::RootCauseTitleMismatch(mismatch) => (
                "fta.root-cause-title-mismatch",
                vec![
                    at(&mismatch.second_diagram, mismatch.second_line),
                    at(&mismatch.first_diagram, mismatch.first_line),
                ],
            ),
            // The errors in one text; `to_findings` has a finding for each.
            Self::Multiple(_) => ("fta.multiple-errors", Vec::new()),
        };
        Finding::new(rule, self.to_string()).at_all(&places)
    }
}

impl FtaError {
    /// The findings of this error: one for each error of a [`FtaError::Multiple`].
    pub fn to_findings(&self) -> Vec<Finding> {
        self.leaves()
            .into_iter()
            .map(ToFinding::to_finding)
            .collect()
    }

    /// [`FtaError::to_findings`] for errors found in `diagram`, a name for a
    /// finding that has no diagram of its own.
    pub fn to_findings_in(&self, diagram: &str) -> Vec<Finding> {
        self.leaves()
            .into_iter()
            .map(|error| {
                let finding = error.to_finding();
                let finding = if error.names_diagram() {
                    finding
                } else {
                    finding.prefixed(&format!("{diagram}: "))
                };
                finding.in_file(diagram)
            })
            .collect()
    }

    /// The errors this one holds: those of a [`FtaError::Multiple`], else itself.
    fn leaves(&self) -> Vec<&FtaError> {
        match self {
            Self::Multiple(errors) => errors.iter().flat_map(Self::leaves).collect(),
            error => vec![error],
        }
    }

    /// Whether the message names the diagram of the error.
    fn names_diagram(&self) -> bool {
        !matches!(
            self,
            Self::MissingArgs { .. }
                | Self::NonStringArg { .. }
                | Self::InvalidFailureModeFqn { .. }
                | Self::InvalidTransferInAlias { .. }
                | Self::InvalidTransferSyntax { .. }
        )
    }
}

fn is_transfer_in(node: &FtaNode) -> bool {
    node.gate_kind == Some(GateKind::TransferIn)
}

/// Legacy guardrail (ported from `safety_analysis_tools.py`): a TRLC
/// fully-qualified name looks like `Package.Record` — exactly two dot-separated
/// identifier segments.
fn is_valid_trlc_fqn(alias: &str) -> bool {
    let parts: Vec<&str> = alias.split('.').collect();
    if parts.len() != 2 {
        return false;
    }
    parts.iter().all(|part| is_valid_identifier(part))
}

/// A single TRLC identifier: `[A-Za-z_][A-Za-z0-9_]*`.
fn is_valid_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    let first_ok = matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_');
    first_ok && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn string_arg(call: &MacroCallDef, index: usize) -> Result<String, FtaError> {
    let line = call.line.unwrap_or(0);
    let arg = call.args.get(index).ok_or_else(|| FtaError::MissingArgs {
        macro_name: call.name.clone(),
        line,
        expected: index + 1,
    })?;
    match arg {
        Arg::String(s) => Ok(s.clone()),
        _ => Err(FtaError::NonStringArg {
            macro_name: call.name.clone(),
            line,
            index,
        }),
    }
}

impl FtaModel {
    /// Build a model from a parsed procedure file, ignoring procedure
    /// definitions and plain text — only the macro *calls* describe topology.
    pub fn from_procedure_file(file: &ProcedureFile) -> Result<Self, FtaError> {
        let mut nodes = Vec::new();
        for stmt in &file.stmts {
            let Statement::MacroCall(call) = stmt else {
                continue;
            };
            let line = call.line;

            let node = match call.name.as_str() {
                FAILURE_MODE => {
                    if call.args.len() < 2 {
                        return Err(FtaError::MissingArgs {
                            macro_name: call.name.clone(),
                            line: line.unwrap_or(0),
                            expected: 2,
                        });
                    }
                    let name = string_arg(call, 0)?;
                    let mut failure_modes = Vec::with_capacity(call.args.len() - 1);
                    for i in 1..call.args.len() {
                        let fm_fqn = string_arg(call, i)?;
                        if !is_valid_trlc_fqn(&fm_fqn) {
                            return Err(FtaError::InvalidFailureModeFqn {
                                line: line.unwrap_or(0),
                                fm_fqn,
                            });
                        }
                        if !failure_modes.contains(&fm_fqn) {
                            failure_modes.push(fm_fqn);
                        }
                    }
                    // Non-empty: the loop above ran at least once (`args.len() >= 2`).
                    let alias = failure_modes[0].clone();
                    FtaNode {
                        kind: NodeKind::FailureMode,
                        name: Some(name),
                        alias,
                        connection: None,
                        gate_kind: None,
                        transfer_target: None,
                        failure_modes,
                        line,
                    }
                }
                INTERMEDIATE_EVENT => FtaNode {
                    kind: NodeKind::IntermediateEvent,
                    name: Some(string_arg(call, 0)?),
                    alias: string_arg(call, 1)?,
                    connection: Some(string_arg(call, 2)?),
                    gate_kind: None,
                    transfer_target: None,
                    failure_modes: Vec::new(),
                    line,
                },
                ROOT_CAUSE => FtaNode {
                    kind: NodeKind::RootCause,
                    name: Some(string_arg(call, 0)?),
                    alias: string_arg(call, 1)?,
                    connection: Some(string_arg(call, 2)?),
                    gate_kind: None,
                    transfer_target: None,
                    failure_modes: Vec::new(),
                    line,
                },
                AND_GATE | OR_GATE | TRANSFER_IN_GATE => {
                    let gate_kind = match call.name.as_str() {
                        AND_GATE => GateKind::And,
                        OR_GATE => GateKind::Or,
                        TRANSFER_IN_GATE => GateKind::TransferIn,
                        _ => unreachable!("matched only by the outer arm pattern"),
                    };
                    let transfer = gate_kind == GateKind::TransferIn;
                    let explicit = transfer && call.args.len() == 4;
                    let syntax_error = |message: &str| FtaError::InvalidTransferSyntax {
                        macro_name: call.name.clone(),
                        line: line.unwrap_or(0),
                        message: message.into(),
                    };
                    if transfer && !matches!(call.args.len(), 2 | 4) {
                        return Err(syntax_error("expected two or four arguments"));
                    }
                    let alias = string_arg(call, if explicit { 2 } else { 0 })?;
                    if transfer && !explicit && !is_valid_trlc_fqn(&alias) {
                        return Err(FtaError::InvalidTransferInAlias {
                            line: line.unwrap_or(0),
                            alias,
                        });
                    }
                    let transfer_target = if explicit {
                        let target = string_arg(call, 1)?;
                        if !is_valid_identifier(&alias)
                            || target.split('.').count() > 3
                            || !target.split('.').all(is_valid_identifier)
                        {
                            return Err(syntax_error("invalid gate alias or transfer destination"));
                        }
                        Some(target)
                    } else {
                        None
                    };
                    FtaNode {
                        kind: NodeKind::Gate,
                        name: explicit.then(|| string_arg(call, 0)).transpose()?,
                        alias,
                        connection: Some(string_arg(call, if explicit { 3 } else { 1 })?),
                        gate_kind: Some(gate_kind),
                        transfer_target,
                        failure_modes: Vec::new(),
                        line,
                    }
                }
                TRANSFER_OUT_EVENT => {
                    let syntax_error = || FtaError::InvalidTransferSyntax {
                        macro_name: call.name.clone(),
                        line: line.unwrap_or(0),
                        message: "expected two arguments and a plain event alias".into(),
                    };
                    if call.args.len() != 2 {
                        return Err(syntax_error());
                    }
                    let alias = string_arg(call, 1)?;
                    if !is_valid_identifier(&alias) {
                        return Err(syntax_error());
                    }
                    FtaNode {
                        kind: NodeKind::TransferOut,
                        name: Some(string_arg(call, 0)?),
                        alias,
                        connection: None,
                        gate_kind: None,
                        transfer_target: None,
                        failure_modes: Vec::new(),
                        line,
                    }
                }
                // Unknown / cosmetic macros are not part of the topology.
                _ => continue,
            };
            nodes.push(node);
        }

        Ok(Self { nodes })
    }

    fn iter_kind(&self, kind: NodeKind) -> impl Iterator<Item = &FtaNode> {
        self.nodes.iter().filter(move |n| n.kind == kind)
    }

    /// Index nodes by alias for O(1) parent lookups during the upward walk.
    /// On a duplicate alias the last node wins and a warning is emitted; in
    /// `strict` mode a [`FtaError::DuplicateAlias`] is pushed to `findings` instead.
    /// `$TransferInGate` nodes are left out: nothing connects below them and
    /// their alias is a destination name that may repeat or equal another node's.
    fn alias_index(
        &self,
        diagram: &str,
        strict: bool,
        findings: &mut Vec<FtaError>,
    ) -> HashMap<&str, &FtaNode> {
        let mut map = HashMap::with_capacity(self.nodes.len());
        for node in self.nodes.iter().filter(|n| !is_transfer_in(n)) {
            if let Some(prev) = map.insert(node.alias.as_str(), node) {
                if strict {
                    findings.push(FtaError::DuplicateAlias {
                        diagram: diagram.to_string(),
                        line: node.line.unwrap_or(0),
                        first_line: prev.line.unwrap_or(0),
                        alias: node.alias.clone(),
                    });
                    continue;
                }
                warn!(
                    "FTA diagram has duplicate alias {:?} at lines {} and {}; \
                     the later definition wins",
                    node.alias,
                    prev.line.unwrap_or(0),
                    node.line.unwrap_or(0),
                );
            }
        }
        map
    }

    /// Return the chain from a node to its root, or nothing if it is dangling or cyclic.
    fn ancestors<'a>(
        &self,
        start: &'a FtaNode,
        by_alias: &HashMap<&str, &'a FtaNode>,
    ) -> Vec<&'a FtaNode> {
        let mut chain = vec![start];
        let mut current = start;
        while let Some(parent) = current
            .connection
            .as_deref()
            .and_then(|alias| by_alias.get(alias).copied())
        {
            if chain.len() > self.nodes.len() {
                return vec![];
            }
            chain.push(parent);
            current = parent;
        }
        if matches!(current.kind, NodeKind::FailureMode | NodeKind::TransferOut) {
            chain
        } else {
            vec![]
        }
    }

    /// Collect failure-mode trees and candidate transfer destinations in this diagram.
    pub fn fault_trees(&self, puml_basename: &str) -> Result<Vec<FaultTree>, FtaError> {
        self.fault_trees_with(puml_basename, false)
    }

    /// Like [`fault_trees`](Self::fault_trees); in `strict` mode a duplicate
    /// alias, a root cause or a transfer gate that does not connect to any
    /// failure mode or transfer-out event is an error instead of a warning. All
    /// such findings of the diagram are reported together in a
    /// [`FtaError::Multiple`].
    pub fn fault_trees_with(
        &self,
        puml_basename: &str,
        strict: bool,
    ) -> Result<Vec<FaultTree>, FtaError> {
        let mut findings = Vec::new();
        let by_alias = self.alias_index(puml_basename, strict, &mut findings);
        let mut explicit_aliases = BTreeSet::new();
        for gate in self.iter_kind(NodeKind::Gate).filter(|g| is_transfer_in(g)) {
            let line = gate.line.unwrap_or(0);
            if by_alias.contains_key(gate.alias.as_str()) {
                return Err(FtaError::TransferAliasCollision {
                    diagram: puml_basename.to_string(),
                    line,
                    alias: gate.alias.clone(),
                });
            }
            if gate.transfer_target.is_some() && !explicit_aliases.insert(&gate.alias) {
                return Err(FtaError::DuplicateTransferAlias {
                    diagram: puml_basename.to_string(),
                    line,
                    alias: gate.alias.clone(),
                });
            }
        }
        // Each destination projects only the causes and outgoing gates below it.
        let mut trees = Vec::new();
        let mut indices: HashMap<&str, Vec<usize>> = HashMap::new();
        for top in &self.nodes {
            let subtree = match top.kind {
                NodeKind::FailureMode => None,
                NodeKind::TransferOut => Some(Subtree {
                    addresses: vec![top.alias.clone()],
                    standalone: true,
                }),
                NodeKind::IntermediateEvent => {
                    let chain = self.ancestors(top, &by_alias);
                    let Some(root) = chain.last().filter(|n| n.kind == NodeKind::FailureMode)
                    else {
                        continue;
                    };
                    Some(Subtree {
                        addresses: root
                            .failure_modes
                            .iter()
                            .map(|fm| format!("{fm}.{}", top.alias))
                            .collect(),
                        standalone: false,
                    })
                }
                _ => continue,
            };
            indices.entry(&top.alias).or_default().push(trees.len());
            trees.push(FaultTree {
                diagram: puml_basename.to_string(),
                failure_modes: top.failure_modes.clone(),
                root_causes: Vec::new(),
                transfers: Vec::new(),
                subtree,
                root_alias: top.alias.clone(),
                title: top.name.clone().unwrap_or_default(),
                line: top.line.unwrap_or(0),
            });
        }

        for rc in self.iter_kind(NodeKind::RootCause) {
            let line = rc.line.unwrap_or(0);
            if !is_valid_identifier(&rc.alias) {
                return Err(FtaError::InvalidRootCauseAlias {
                    diagram: puml_basename.to_string(),
                    line,
                    alias: rc.alias.clone(),
                });
            }
            let chain = self.ancestors(rc, &by_alias);
            if chain.is_empty() {
                if strict {
                    findings.push(FtaError::DanglingRootCause {
                        diagram: puml_basename.to_string(),
                        line,
                        alias: rc.alias.clone(),
                    });
                    continue;
                }
                warn!(
                    "FTA {}:{}: root cause {:?} does not connect to any failure mode; \
                     it is dropped from the generated TRLC stub",
                    puml_basename, line, rc.alias,
                );
                continue;
            }
            for &index in chain
                .iter()
                .flat_map(|node| indices.get(node.alias.as_str()).into_iter().flatten())
            {
                let tree = &mut trees[index];
                if !tree.root_causes.iter().any(|r| r.name == rc.alias) {
                    tree.root_causes.push(TreeRootCause {
                        name: rc.alias.clone(),
                        title: rc.name.clone().unwrap_or_default(),
                        diagram: puml_basename.to_string(),
                        line,
                    });
                }
            }
        }

        let transfer_gates = self.iter_kind(NodeKind::Gate).filter(|g| is_transfer_in(g));
        for gate in transfer_gates {
            let line = gate.line.unwrap_or(0);
            let chain = self.ancestors(gate, &by_alias);
            if chain.is_empty() {
                if strict {
                    findings.push(FtaError::DanglingTransferGate {
                        diagram: puml_basename.to_string(),
                        line,
                        alias: gate.alias.clone(),
                    });
                    continue;
                }
                warn!(
                    "FTA {}:{}: transfer gate {:?} does not connect to any failure mode; \
                     it is ignored",
                    puml_basename, line, gate.alias,
                );
                continue;
            }
            for &index in chain
                .iter()
                .flat_map(|node| indices.get(node.alias.as_str()).into_iter().flatten())
            {
                let tree = &mut trees[index];
                if !tree.transfers.iter().any(|t| t.alias == gate.alias) {
                    tree.transfers.push(TreeTransfer {
                        target: gate
                            .transfer_target
                            .clone()
                            .unwrap_or_else(|| gate.alias.clone()),
                        alias: gate.alias.clone(),
                        label: gate.name.clone(),
                        line,
                    });
                }
            }
        }

        match findings.len() {
            0 => Ok(trees),
            1 => Err(findings.remove(0)),
            _ => Err(FtaError::Multiple(findings)),
        }
    }
}

/// [`resolve`] without the strict checks; for tests that only need the inherited causes.
#[cfg(test)]
fn resolve_transfers(trees: &mut [FaultTree]) -> Result<(), FtaError> {
    resolve(trees, false).map(|_| ())
}

/// Link every `$TransferInGate` to the destination it names (a failure-mode
/// tree, an intermediate event of one, or a `$TransferOutEvent`) and give each
/// tree the root causes below all destinations it transfers into, directly or
/// transitively.  `trees` must hold the trees of every diagram of one
/// `fault_trees` target.  Returns `edges[i]`, the destination tree of each gate
/// of tree `i`, in gate order.
///
/// Fails when a target is covered by no tree or by several, when a gate label
/// does not match its destination, or when transfers form a cycle (including a
/// tree transferring into itself).  A `$TransferOutEvent` no failure mode reaches
/// is warned about, or with `strict` reported as an error for each such event.
/// Also warns about each failure mode tree that still has no root cause and about
/// a gate transferring into a branch of its own tree.
fn resolve(trees: &mut [FaultTree], strict: bool) -> Result<Vec<Vec<usize>>, FtaError> {
    let edges = transfer_edges(trees)?;
    if let Some(cycle) = find_cycle(&edges) {
        let (description, places) = describe_cycle(trees, &cycle);
        return Err(FtaError::TransferCycle {
            cycle: description,
            places,
        });
    }

    let own: Vec<Vec<TreeRootCause>> = trees.iter().map(|t| t.root_causes.clone()).collect();
    for (i, tree) in trees.iter_mut().enumerate() {
        let mut reachable = vec![false; own.len()];
        let mut pending = edges[i].clone();
        while let Some(j) = pending.pop() {
            if !std::mem::replace(&mut reachable[j], true) {
                pending.extend(&edges[j]);
            }
        }
        for j in (0..own.len()).filter(|&j| reachable[j]) {
            for rc in &own[j] {
                if !tree
                    .root_causes
                    .iter()
                    .any(|r| r.name == rc.name && r.title == rc.title)
                {
                    tree.root_causes.push(rc.clone());
                }
            }
        }
    }

    let mut used = vec![false; trees.len()];
    let mut pending: Vec<_> = trees
        .iter()
        .enumerate()
        .filter(|(_, tree)| tree.subtree.is_none())
        .map(|(i, _)| i)
        .collect();
    while let Some(i) = pending.pop() {
        if !std::mem::replace(&mut used[i], true) {
            pending.extend(&edges[i]);
        }
    }
    let mut unreachable = Vec::new();
    for (i, tree) in trees.iter().enumerate() {
        if !used[i] && tree.subtree.as_ref().is_some_and(|s| s.standalone) {
            unreachable.push(FtaError::UnreachableTransferOut {
                diagram: tree.diagram.clone(),
                line: tree.line,
                alias: tree.root_alias.clone(),
            });
        }
    }
    if strict {
        match unreachable.len() {
            0 => {}
            1 => return Err(unreachable.remove(0)),
            _ => return Err(FtaError::Multiple(unreachable)),
        }
    }
    for finding in &unreachable {
        warn!("{finding}");
    }
    warn_transfers_into_own_tree(trees, &edges);
    for tree in trees
        .iter()
        .filter(|t| t.subtree.is_none() && t.root_causes.is_empty())
    {
        warn!(
            "FTA {}: failure mode(s) {:?} have no root cause; they stay uncovered \
             in the traceability report",
            tree.diagram, tree.failure_modes,
        );
    }
    Ok(edges)
}

/// Warn about each gate of a failure-mode tree that transfers into an
/// intermediate event of that same tree: its causes are already part of it.
fn warn_transfers_into_own_tree(trees: &[FaultTree], edges: &[Vec<usize>]) {
    for (tree, targets) in trees.iter().zip(edges).filter(|(t, _)| t.subtree.is_none()) {
        for (transfer, &target) in tree.transfers.iter().zip(targets) {
            let own_branch = trees[target].subtree.as_ref().is_some_and(|s| {
                !s.standalone
                    && tree.failure_modes.iter().any(|fm| {
                        s.addresses.iter().any(|address| {
                            address
                                .strip_prefix(fm.as_str())
                                .is_some_and(|rest| rest.starts_with('.'))
                        })
                    })
            });
            if own_branch {
                warn!(
                    "FTA {}:{}: $TransferInGate {:?} transfers into {:?}, a branch of its own \
                     failure mode tree; its root causes already belong to that tree",
                    tree.diagram, transfer.line, transfer.alias, transfer.target,
                );
            }
        }
    }
}

/// `edges[i]` lists the destination of each gate of tree `i`, in gate order.
fn transfer_edges(trees: &[FaultTree]) -> Result<Vec<Vec<usize>>, FtaError> {
    let mut owners: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, tree) in trees.iter().enumerate() {
        for address in tree
            .subtree
            .as_ref()
            .map_or(&tree.failure_modes, |s| &s.addresses)
        {
            let entries = owners.entry(address.as_str()).or_default();
            if let Some(&first) = entries.first() {
                if tree.subtree.as_ref().is_some_and(|s| s.standalone) {
                    return Err(FtaError::DuplicateTransferOut {
                        diagram: tree.diagram.clone(),
                        line: tree.line,
                        alias: address.clone(),
                        first_diagram: trees[first].diagram.clone(),
                        first_line: trees[first].line,
                    });
                }
            }
            entries.push(i);
        }
    }

    let mut edges: Vec<Vec<usize>> = vec![Vec::new(); trees.len()];
    for (i, tree) in trees.iter().enumerate() {
        for transfer in &tree.transfers {
            let candidates = owners.get(transfer.target.as_str()).map(Vec::as_slice);
            let target_tree = match candidates {
                None | Some([]) => {
                    return Err(FtaError::UnknownTransferTarget {
                        diagram: tree.diagram.clone(),
                        line: transfer.line,
                        target: transfer.target.clone(),
                    });
                }
                Some([single]) => *single,
                Some(several) => {
                    let owners = several
                        .iter()
                        .map(|&j| format!("{}:{}", trees[j].diagram, trees[j].line))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(FtaError::AmbiguousTransferTarget {
                        diagram: tree.diagram.clone(),
                        line: transfer.line,
                        target: transfer.target.clone(),
                        owners,
                    });
                }
            };
            if let Some(label) = &transfer.label {
                let expected = &trees[target_tree].title;
                if label != expected {
                    return Err(FtaError::TransferLabelMismatch {
                        diagram: tree.diagram.clone(),
                        line: transfer.line,
                        alias: transfer.alias.clone(),
                        label: label.clone(),
                        expected: expected.clone(),
                    });
                }
            }
            edges[i].push(target_tree);
        }
    }
    Ok(edges)
}

/// `a (x.puml:3) -> b (y.puml:7) -> a`: each tree with the line of its gate
/// that leads to the next tree of `cycle` (first and last entries equal); and
/// the diagram and line of each such gate.
fn describe_cycle(trees: &[FaultTree], cycle: &[usize]) -> (String, Vec<(String, usize)>) {
    let mut places = Vec::new();
    let mut steps: Vec<String> = cycle
        .windows(2)
        .map(|pair| {
            let (from, to) = (&trees[pair[0]], &trees[pair[1]]);
            let line = from
                .transfers
                .iter()
                .find(|t| {
                    to.subtree
                        .as_ref()
                        .map_or(&to.failure_modes, |s| &s.addresses)
                        .contains(&t.target)
                })
                .map_or(0, |t| t.line);
            places.push((from.diagram.clone(), line));
            format!("{} ({}:{})", from.root_alias, from.diagram, line)
        })
        .collect();
    steps.push(trees[cycle[0]].root_alias.clone());
    (steps.join(" -> "), places)
}

/// First cycle found in the directed graph, as a node path whose first and
/// last entries are the same node.
fn find_cycle(edges: &[Vec<usize>]) -> Option<Vec<usize>> {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        Unvisited,
        OnPath,
        Done,
    }

    let mut state = vec![State::Unvisited; edges.len()];
    // (node, index of the next outgoing edge to follow)
    let mut path: Vec<(usize, usize)> = Vec::new();
    for start in 0..edges.len() {
        if state[start] != State::Unvisited {
            continue;
        }
        state[start] = State::OnPath;
        path.push((start, 0));
        while let Some(frame) = path.last_mut() {
            let node = frame.0;
            let Some(&next) = edges[node].get(frame.1) else {
                state[node] = State::Done;
                path.pop();
                continue;
            };
            frame.1 += 1;
            match state[next] {
                State::Unvisited => {
                    state[next] = State::OnPath;
                    path.push((next, 0));
                }
                State::OnPath => {
                    let from = path
                        .iter()
                        .position(|&(n, _)| n == next)
                        .expect("an on-path node is on the path");
                    let mut cycle: Vec<usize> = path[from..].iter().map(|&(n, _)| n).collect();
                    cycle.push(next);
                    return Some(cycle);
                }
                State::Done => {}
            }
        }
    }
    None
}

/// Merge the root causes of every fault tree of one `fta_package` into a
/// single, deduplicated set (one entry per root-cause name, sorted by name): a
/// root cause shared by several trees keeps a single record with its
/// `failure_modes` merged. `trees` must hold the trees of every diagram of one
/// `fault_trees` target: each tree first gains the root causes of the trees its
/// `$TransferInGate`s lead to, directly or transitively (an inherited root
/// cause keeps the diagram and line of its own `$RootCause` call).
///
/// Fails when a transfer target is covered by no tree or by several, when
/// transfers form a cycle (including a tree transferring into itself), or when
/// the same root cause carries two different titles.  Warns about each tree
/// that has no root cause.
pub fn merge_root_causes(trees: &[FaultTree]) -> Result<Vec<RootCauseStub>, FtaError> {
    analyze(trees, false).map(|(causes, _)| causes)
}

/// Resolve the diagram set and produce traceability and rendering evidence.
pub fn analyze(
    trees: &[FaultTree],
    strict: bool,
) -> Result<(Vec<RootCauseStub>, String), FtaError> {
    let targets: BTreeSet<_> = trees
        .iter()
        .flat_map(|t| t.transfers.iter().map(|g| g.target.as_str()))
        .collect();
    let authored: Vec<_> = trees
        .iter()
        .filter(|tree| {
            tree.subtree.as_ref().is_none_or(|s| {
                s.standalone
                    || s.addresses
                        .iter()
                        .any(|alias| targets.contains(alias.as_str()))
            })
        })
        .cloned()
        .collect();
    let mut trees = authored.clone();
    let edges = resolve(&mut trees, strict)?;
    let mut merged: BTreeMap<String, RootCauseStub> = BTreeMap::new();
    for tree in trees.iter().filter(|t| t.subtree.is_none()) {
        for rc in &tree.root_causes {
            let Some(existing) = merged.get_mut(&rc.name) else {
                merged.insert(
                    rc.name.clone(),
                    RootCauseStub {
                        name: rc.name.clone(),
                        title: rc.title.clone(),
                        diagram: rc.diagram.clone(),
                        line: rc.line,
                        failure_modes: tree.failure_modes.clone(),
                    },
                );
                continue;
            };
            if existing.title != rc.title {
                return Err(FtaError::RootCauseTitleMismatch(Box::new(TitleMismatch {
                    name: rc.name.clone(),
                    first_diagram: existing.diagram.clone(),
                    first_line: existing.line,
                    first_title: existing.title.clone(),
                    second_diagram: rc.diagram.clone(),
                    second_line: rc.line,
                    second_title: rc.title.clone(),
                })));
            }
            for fm in &tree.failure_modes {
                if !existing.failure_modes.contains(fm) {
                    existing.failure_modes.push(fm.clone());
                }
            }
        }
    }
    let json = render_index(&authored, &trees, &edges);
    Ok((merged.into_values().collect(), json))
}

/// Render merged [`RootCauseStub`]s (see [`merge_root_causes`]) as one TRLC
/// file: a `RootCause` record per entry, importing `ScoreReq` plus every
/// package referenced by a `failure_modes` fully-qualified name (no imports
/// without records). Output order is deterministic.
pub fn render_trlc_stub(package: &str, root_causes: &[RootCauseStub]) -> String {
    let records: Vec<TrlcRecord> = root_causes
        .iter()
        .map(|rc| TrlcRecord {
            record_type: "ScoreReq.RootCause".to_string(),
            name: rc.name.clone(),
            fields: vec![
                ("title", TrlcValue::Text(rc.title.clone())),
                ("diagram", TrlcValue::Text(rc.diagram.clone())),
                ("line", TrlcValue::Integer(rc.line as u64)),
                (
                    "failure_modes",
                    TrlcValue::List(
                        rc.failure_modes
                            .iter()
                            .map(|fm| TrlcValue::Reference(fm.clone()))
                            .collect(),
                    ),
                ),
            ],
        })
        .collect();
    render_trlc_file("FTA diagrams", package, &records)
}

/// Render the fault trees as the JSON index of what each diagram draws
/// (`fault_trees.json`): per tree its diagram, the failure modes of its top
/// node, its own root causes and the targets its transfer gates name.
/// Pass the trees as produced per diagram, before [`merge_root_causes`] adds
/// inherited root causes, which a diagram does not draw.
///
/// This form has no transfer evidence (`transfer_links`, `via`); [`analyze`]
/// adds both.
pub fn render_fault_trees_json(trees: &[FaultTree]) -> String {
    render_index(trees, &[], &[])
}

/// The JSON index of [`render_fault_trees_json`] plus, when `edges` resolved the
/// transfers (see [`resolve`]):
/// - `trees` also lists the `$TransferOutEvent` roots, with empty
///   `failure_modes`; their `transfers` entries may be transfer-out aliases or
///   `FailureMode.EventAlias` rather than failure-mode names;
/// - `transfer_links`: for every gate of a failure-mode or transfer-out tree,
///   the gate and the diagram and alias of the destination it resolves to;
/// - `via`: for each root cause and failure mode, the gates through which the
///   failure mode inherits the cause. Causes the failure mode's tree draws
///   itself are not listed.
///
/// Both additions are optional, so the format stays at `version` 1.
fn render_index(authored: &[FaultTree], resolved: &[FaultTree], edges: &[Vec<usize>]) -> String {
    #[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Serialize)]
    struct Gate<'a> {
        diagram: &'a str,
        line: usize,
        alias: &'a str,
    }
    #[derive(Serialize)]
    struct TransferLink<'a> {
        gate: Gate<'a>,
        target: &'a str,
        destination_diagram: &'a str,
        destination_alias: &'a str,
    }
    #[derive(Serialize)]
    struct TreeJson<'a> {
        diagram: &'a str,
        failure_modes: &'a [String],
        root_causes: Vec<&'a str>,
        transfers: Vec<&'a str>,
    }
    #[derive(Serialize)]
    struct IndexJson<'a> {
        version: u32,
        trees: Vec<TreeJson<'a>>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        transfer_links: Vec<TransferLink<'a>>,
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        via: BTreeMap<&'a str, BTreeMap<&'a str, BTreeSet<Gate<'a>>>>,
    }
    let mut via = BTreeMap::<_, BTreeMap<_, BTreeSet<_>>>::new();
    let mut transfer_links = Vec::new();
    for (i, tree) in authored
        .iter()
        .enumerate()
        .filter(|(_, t)| t.subtree.is_none())
    {
        let mut pending = vec![i];
        let mut visited = BTreeSet::new();
        while let Some(j) = pending.pop() {
            if !visited.insert(j) {
                continue;
            }
            let Some(targets) = edges.get(j) else {
                continue;
            };
            for (transfer, &target) in authored[j].transfers.iter().zip(targets) {
                pending.push(target);
                for cause in resolved[target]
                    .root_causes
                    .iter()
                    .filter(|cause| tree.root_causes.iter().all(|own| own.name != cause.name))
                {
                    for fm in &tree.failure_modes {
                        via.entry(cause.name.as_str())
                            .or_default()
                            .entry(fm.as_str())
                            .or_default()
                            .insert(Gate {
                                diagram: &authored[j].diagram,
                                line: transfer.line,
                                alias: &transfer.alias,
                            });
                    }
                }
            }
        }
    }
    for (i, tree) in authored
        .iter()
        .enumerate()
        .filter(|(_, t)| t.subtree.as_ref().is_none_or(|s| s.standalone))
    {
        for (transfer, &target) in tree
            .transfers
            .iter()
            .zip(edges.get(i).into_iter().flatten())
        {
            let destination = &authored[target];
            transfer_links.push(TransferLink {
                gate: Gate {
                    diagram: &tree.diagram,
                    line: transfer.line,
                    alias: &transfer.alias,
                },
                target: &transfer.target,
                destination_diagram: &destination.diagram,
                destination_alias: &destination.root_alias,
            });
        }
    }
    let index = IndexJson {
        version: 1,
        trees: authored
            .iter()
            .filter(|t| t.subtree.as_ref().is_none_or(|s| s.standalone))
            .map(|tree| TreeJson {
                diagram: &tree.diagram,
                failure_modes: &tree.failure_modes,
                root_causes: tree.root_causes.iter().map(|rc| rc.name.as_str()).collect(),
                transfers: tree.transfers.iter().map(|t| t.target.as_str()).collect(),
            })
            .collect(),
        transfer_links,
        via,
    };
    let mut json = serde_json::to_string_pretty(&index).expect("fault trees serialize to JSON");
    json.push('\n');
    json
}

#[cfg(test)]
mod tests {
    use super::*;
    use parser_core::DiagramParser;
    use procedure_preprocessor::{
        Arg, MacroCallDef, ProcedureFile, ProcedureParserService, Statement,
    };
    use puml_utils::LogLevel;
    use std::path::PathBuf;
    use std::rc::Rc;

    fn mk_call(name: &str, args: &[&str], line: usize) -> Statement {
        Statement::MacroCall(MacroCallDef {
            name: name.to_string(),
            args: args.iter().map(|a| Arg::String(a.to_string())).collect(),
            line: Some(line),
        })
    }

    fn model_from_stmts(stmts: Vec<Statement>) -> FtaModel {
        FtaModel::from_procedure_file(&ProcedureFile { stmts }).expect("fta model")
    }

    const SAMPLE: &str = r#"
!procedure $FailureMode($name, $alias)
  rectangle "$name" as $alias
!endprocedure
!procedure $IntermediateEvent($name, $alias, $connection)
  rectangle "$name" as $alias
!endprocedure
!procedure $RootCause($name, $alias, $connection)
  usecase "$name" as $alias
!endprocedure
!procedure $OrGate($alias, $connection)
  rectangle " " as $alias
!endprocedure
!procedure $AndGate($alias, $connection)
  rectangle " " as $alias
!endprocedure
$FailureMode("SampleFailureMode takes over the world", "SampleLibrary.SampleFailureMode")
$OrGate("OG1", "SampleLibrary.SampleFailureMode")
$IntermediateEvent("SampleFailureMode is Angry", "IEF", "OG1")
$RootCause("Just bad luck", "JustBadLuck", "OG1")
$AndGate("AG2", "IEF")
$RootCause("No More Cookies", "NoMoreCookies", "AG2")
$RootCause("No More Coffee", "NoMoreCoffee", "AG2")
"#;

    fn model_from(content: &str) -> FtaModel {
        let path = Rc::new(PathBuf::from("sample_fta.puml"));
        let parsed = ProcedureParserService
            .parse_file(&path, content, LogLevel::Warn)
            .expect("procedure parse");
        FtaModel::from_procedure_file(&parsed).expect("fta model")
    }

    #[test]
    fn builds_all_topology_nodes() {
        let model = model_from(SAMPLE);
        assert_eq!(model.iter_kind(NodeKind::FailureMode).count(), 1);
        assert_eq!(model.iter_kind(NodeKind::RootCause).count(), 3);
        assert_eq!(model.iter_kind(NodeKind::Gate).count(), 2);
        assert_eq!(model.iter_kind(NodeKind::IntermediateEvent).count(), 1);
    }

    #[test]
    fn fault_tree_groups_root_causes_under_failure_mode() {
        let model = model_from(SAMPLE);
        let trees: Vec<_> = model
            .fault_trees("sample_fta.puml")
            .expect("fault trees")
            .into_iter()
            .filter(|tree| tree.subtree.is_none())
            .collect();
        assert_eq!(trees.len(), 1);
        assert_eq!(trees[0].diagram, "sample_fta.puml");
        assert_eq!(
            trees[0].failure_modes,
            vec!["SampleLibrary.SampleFailureMode".to_string()]
        );
        let mut root_causes: Vec<&str> = trees[0]
            .root_causes
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        root_causes.sort_unstable();
        assert_eq!(
            root_causes,
            vec!["JustBadLuck", "NoMoreCoffee", "NoMoreCookies"]
        );
    }

    #[test]
    fn is_valid_trlc_fqn_matches_package_record() {
        assert!(is_valid_trlc_fqn("Pkg.Record"));
        assert!(is_valid_trlc_fqn("_Lib.Foo_1"));
        assert!(!is_valid_trlc_fqn("NoDot"));
        assert!(!is_valid_trlc_fqn("A.B.C"));
        assert!(!is_valid_trlc_fqn(""));
        assert!(!is_valid_trlc_fqn("."));
        assert!(!is_valid_trlc_fqn("1Bad.Record"));
    }

    #[test]
    fn multiple_failure_modes_produce_independent_trees() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM one", "Lib.FmA"], 1),
            mk_call(OR_GATE, &["OGA", "Lib.FmA"], 2),
            mk_call(ROOT_CAUSE, &["cm a", "CmA", "OGA"], 3),
            mk_call(FAILURE_MODE, &["FM two", "Lib.FmB"], 4),
            mk_call(OR_GATE, &["OGB", "Lib.FmB"], 5),
            mk_call(ROOT_CAUSE, &["cm b", "CmB", "OGB"], 6),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert_eq!(trees.len(), 2);
        assert_eq!(trees[0].failure_modes, vec!["Lib.FmA".to_string()]);
        assert_eq!(trees[0].root_causes.len(), 1);
        assert_eq!(trees[0].root_causes[0].name, "CmA");
        assert_eq!(trees[1].failure_modes, vec!["Lib.FmB".to_string()]);
        assert_eq!(trees[1].root_causes.len(), 1);
        assert_eq!(trees[1].root_causes[0].name, "CmB");
    }

    #[test]
    fn cyclic_connections_terminate_without_hanging() {
        // G1 -> G2 -> G1 cycle, no reachable failure mode.  The bounded walk must
        // return without looping forever, and the root cause is dropped.
        let model = model_from_stmts(vec![
            mk_call(OR_GATE, &["G1", "G2"], 1),
            mk_call(OR_GATE, &["G2", "G1"], 2),
            mk_call(ROOT_CAUSE, &["cm", "Cm", "G1"], 3),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert!(trees.is_empty());
    }

    #[test]
    fn missing_argument_is_an_error() {
        let file = ProcedureFile {
            stmts: vec![mk_call(FAILURE_MODE, &["only name"], 1)],
        };
        let err = FtaModel::from_procedure_file(&file).unwrap_err();
        assert!(matches!(err, FtaError::MissingArgs { .. }));
    }

    #[test]
    fn non_string_argument_is_an_error() {
        let file = ProcedureFile {
            stmts: vec![Statement::MacroCall(MacroCallDef {
                name: FAILURE_MODE.to_string(),
                args: vec![Arg::Number(1), Arg::String("Lib.Fm".to_string())],
                line: Some(1),
            })],
        };
        let err = FtaModel::from_procedure_file(&file).unwrap_err();
        assert!(matches!(err, FtaError::NonStringArg { index: 0, .. }));
    }

    #[test]
    fn duplicate_alias_last_write_wins_and_root_cause_is_attributed_correctly() {
        // Two failure modes happen to share the same failure-mode alias; only
        // the last one is reachable via `alias_index`, so the root cause's
        // ancestry resolves through it regardless of which node "wins".
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM first", "Lib.Fm"], 1),
            mk_call(FAILURE_MODE, &["FM second", "Lib.Fm"], 2),
            mk_call(OR_GATE, &["OG", "Lib.Fm"], 3),
            mk_call(ROOT_CAUSE, &["cm", "Cm", "OG"], 4),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert_eq!(trees.len(), 2);
        for tree in &trees {
            assert_eq!(tree.failure_modes, vec!["Lib.Fm".to_string()]);
            assert_eq!(tree.root_causes.len(), 1);
            assert_eq!(tree.root_causes[0].name, "Cm");
        }
    }

    #[test]
    fn failure_mode_alias_equals_first_failure_mode() {
        let model = model_from_stmts(vec![mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1)]);
        let te = model.iter_kind(NodeKind::FailureMode).next().unwrap();
        assert_eq!(te.alias, "Lib.Fm");
        assert_eq!(te.failure_modes, vec!["Lib.Fm".to_string()]);
    }

    #[test]
    fn failure_mode_with_multiple_failure_modes_dedups_and_keeps_order() {
        let model = model_from_stmts(vec![mk_call(
            FAILURE_MODE,
            &["Top", "Lib.A", "Lib.B", "Lib.A"],
            1,
        )]);
        let te = model.iter_kind(NodeKind::FailureMode).next().unwrap();
        assert_eq!(te.alias, "Lib.A");
        assert_eq!(
            te.failure_modes,
            vec!["Lib.A".to_string(), "Lib.B".to_string()]
        );
    }

    #[test]
    fn failure_mode_rejects_invalid_failure_mode_fqn() {
        let file = ProcedureFile {
            stmts: vec![mk_call(FAILURE_MODE, &["Top", "NotDotted"], 2)],
        };
        let err = FtaModel::from_procedure_file(&file).unwrap_err();
        assert!(matches!(
            err,
            FtaError::InvalidFailureModeFqn { line: 2, .. }
        ));
    }

    #[test]
    fn fault_tree_keeps_failure_mode_fqn() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(OR_GATE, &["OG", "Lib.Fm"], 2),
            mk_call(ROOT_CAUSE, &["cm", "Cm", "OG"], 3),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert_eq!(trees.len(), 1);
        assert_eq!(trees[0].failure_modes, vec!["Lib.Fm".to_string()]);
        assert_eq!(
            trees[0].root_causes,
            vec![TreeRootCause {
                name: "Cm".into(),
                title: "cm".into(),
                diagram: "d.puml".into(),
                line: 3,
            }]
        );
    }

    #[test]
    fn fault_tree_covers_every_failure_mode_of_its_top_node() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["Top", "Lib.A", "Lib.B"], 1),
            mk_call(OR_GATE, &["OG", "Lib.A"], 4),
            mk_call(ROOT_CAUSE, &["Root", "TooBig", "OG"], 5),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert_eq!(trees.len(), 1);
        assert_eq!(
            trees[0].failure_modes,
            vec!["Lib.A".to_string(), "Lib.B".to_string()]
        );
        assert_eq!(trees[0].root_causes[0].name, "TooBig");
    }

    #[test]
    fn root_cause_rejects_dotted_alias() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(OR_GATE, &["OG", "Lib.Fm"], 2),
            mk_call(ROOT_CAUSE, &["cm", "Lib.Cm", "OG"], 3),
        ]);
        let err = model.fault_trees("d.puml").unwrap_err();
        assert!(matches!(
            err,
            FtaError::InvalidRootCauseAlias { line: 3, .. }
        ));
    }

    #[test]
    fn fault_trees_drop_dangling_root_cause_with_warning() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(ROOT_CAUSE, &["cm", "Cm", "MissingGate"], 2),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert_eq!(trees.len(), 1);
        assert!(trees[0].root_causes.is_empty());
    }

    #[test]
    fn strict_rejects_dangling_root_cause() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(ROOT_CAUSE, &["cm", "Cm", "MissingGate"], 2),
        ]);
        let err = model.fault_trees_with("d.puml", true).unwrap_err();
        assert!(matches!(
            &err,
            FtaError::DanglingRootCause { diagram, line: 2, alias }
                if diagram == "d.puml" && alias == "Cm"
        ));
        assert!(err.to_string().contains("d.puml:2"));
        assert!(model.fault_trees_with("d.puml", false).is_ok());
    }

    #[test]
    fn strict_rejects_dangling_transfer_gate() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(TRANSFER_IN_GATE, &["Other.Fm", "MissingGate"], 2),
        ]);
        let err = model.fault_trees_with("d.puml", true).unwrap_err();
        assert!(matches!(
            &err,
            FtaError::DanglingTransferGate { diagram, line: 2, alias }
                if diagram == "d.puml" && alias == "Other.Fm"
        ));
        assert!(model.fault_trees_with("d.puml", false).is_ok());
    }

    #[test]
    fn strict_rejects_duplicate_alias() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(OR_GATE, &["OG", "Lib.Fm"], 2),
            mk_call(OR_GATE, &["OG", "Lib.Fm"], 3),
            mk_call(ROOT_CAUSE, &["cm", "Cm", "OG"], 4),
        ]);
        let err = model.fault_trees_with("d.puml", true).unwrap_err();
        assert!(matches!(
            &err,
            FtaError::DuplicateAlias { diagram, line: 3, first_line: 2, alias }
                if diagram == "d.puml" && alias == "OG"
        ));
        assert!(model.fault_trees_with("d.puml", false).is_ok());
    }

    #[test]
    fn strict_reports_all_findings_together() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(ROOT_CAUSE, &["a", "A", "Missing"], 2),
            mk_call(ROOT_CAUSE, &["b", "B", "AlsoMissing"], 3),
            mk_call(TRANSFER_IN_GATE, &["Other.Fm", "MissingGate"], 4),
        ]);
        let err = model.fault_trees_with("d.puml", true).unwrap_err();
        let FtaError::Multiple(findings) = &err else {
            panic!("expected Multiple, got {err}");
        };
        assert_eq!(findings.len(), 3);
        let text = err.to_string();
        assert!(
            text.contains("d.puml:2") && text.contains("d.puml:3") && text.contains("d.puml:4")
        );
    }

    #[test]
    fn to_findings_lists_each_error_of_multiple() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(ROOT_CAUSE, &["a", "A", "Missing"], 2),
            mk_call(ROOT_CAUSE, &["b", "B", "AlsoMissing"], 3),
        ]);
        let err = model.fault_trees_with("d.puml", true).unwrap_err();

        let findings = err.to_findings();

        let places: Vec<_> = findings.iter().map(|f| f.locations()[0].line).collect();
        assert_eq!(places, [2, 3]);
        assert!(findings
            .iter()
            .all(|finding| finding.rule() == "fta.dangling-root-cause"));
    }

    fn tree(diagram: &str, fms: &[&str], rcs: &[(&str, &str, usize)]) -> FaultTree {
        FaultTree {
            diagram: diagram.into(),
            failure_modes: fms.iter().map(|f| f.to_string()).collect(),
            root_causes: rcs
                .iter()
                .map(|(name, title, line)| TreeRootCause {
                    name: name.to_string(),
                    title: title.to_string(),
                    diagram: diagram.into(),
                    line: *line,
                })
                .collect(),
            transfers: Vec::new(),
            subtree: None,
            root_alias: fms[0].into(),
            title: String::new(),
            line: 0,
        }
    }

    fn transferring(mut tree: FaultTree, targets: &[&str]) -> FaultTree {
        tree.transfers = targets
            .iter()
            .enumerate()
            .map(|(i, target)| TreeTransfer {
                target: target.to_string(),
                alias: target.to_string(),
                label: None,
                line: 10 + i,
            })
            .collect();
        tree
    }

    fn root_cause_names(tree: &FaultTree) -> Vec<&str> {
        let mut names: Vec<&str> = tree.root_causes.iter().map(|r| r.name.as_str()).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn check_reports_unreachable_partial_tree_without_generating_orphan_root_causes() {
        let model = model_from_stmts(vec![
            mk_call(TRANSFER_OUT_EVENT, &["Shared", "Shared"], 2),
            mk_call(ROOT_CAUSE, &["Root cause", "Cause", "Shared"], 3),
        ]);
        let trees = model.fault_trees("partial.puml").unwrap();
        let error = analyze(&trees, true).unwrap_err();
        assert!(
            matches!(error, FtaError::UnreachableTransferOut { ref diagram, line: 2, .. } if diagram == "partial.puml")
        );
        assert!(analyze(&trees, false).unwrap().0.is_empty());
    }

    #[test]
    fn check_reports_every_unreachable_partial_tree_together() {
        let model = model_from_stmts(vec![
            mk_call(TRANSFER_OUT_EVENT, &["First", "First"], 2),
            mk_call(TRANSFER_OUT_EVENT, &["Second", "Second"], 3),
        ]);
        let error = analyze(&model.fault_trees("partial.puml").unwrap(), true).unwrap_err();
        let findings = error.to_findings();
        assert_eq!(findings.len(), 2);
        assert!(findings
            .iter()
            .all(|finding| finding.rule() == "fta.unreachable-transfer-out"));
    }

    #[test]
    fn explicit_transfer_rejects_mismatched_label_at_the_gate() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["A", "Demo.A"], 1),
            mk_call(
                TRANSFER_IN_GATE,
                &["Wrong label", "Shared", "Gate", "Demo.A"],
                2,
            ),
            mk_call(TRANSFER_OUT_EVENT, &["Shared", "Shared"], 3),
        ]);
        let error = analyze(&model.fault_trees("mixed.puml").unwrap(), false).unwrap_err();
        assert!(matches!(
            error,
            FtaError::TransferLabelMismatch { line: 2, .. }
        ));
        assert!(error
            .to_string()
            .contains("does not match destination label"));
    }

    #[test]
    fn duplicate_explicit_gate_alias_is_not_reported_as_an_alias_collision() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["A", "Demo.A"], 1),
            mk_call(TRANSFER_IN_GATE, &["S", "S", "Gate", "Demo.A"], 2),
            mk_call(TRANSFER_IN_GATE, &["S", "S", "Gate", "Demo.A"], 3),
        ]);
        let error = model.fault_trees("dup.puml").unwrap_err();
        assert!(matches!(
            error,
            FtaError::DuplicateTransferAlias { line: 3, .. }
        ));
    }

    #[test]
    fn transfer_out_event_with_one_argument_is_a_syntax_error() {
        let file = ProcedureFile {
            stmts: vec![mk_call(TRANSFER_OUT_EVENT, &["Shared"], 4)],
        };
        assert!(matches!(
            FtaModel::from_procedure_file(&file).unwrap_err(),
            FtaError::InvalidTransferSyntax { line: 4, .. }
        ));
    }

    #[test]
    fn ambiguous_target_names_the_line_of_each_owner() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["A", "Demo.A"], 1),
            mk_call(INTERMEDIATE_EVENT, &["X", "X", "Demo.A"], 2),
            mk_call(INTERMEDIATE_EVENT, &["X", "X", "Demo.A"], 3),
            mk_call(FAILURE_MODE, &["B", "Demo.B"], 4),
            mk_call(TRANSFER_IN_GATE, &["X", "Demo.A.X", "XIn", "Demo.B"], 5),
        ]);
        let error = analyze(&model.fault_trees("dup.puml").unwrap(), false).unwrap_err();
        assert!(error.to_string().contains("dup.puml:2, dup.puml:3"));
    }

    #[test]
    fn transfer_in_gate_alias_must_be_a_trlc_fqn() {
        let file = ProcedureFile {
            stmts: vec![mk_call(TRANSFER_IN_GATE, &["Transfer1", "Lib.Fm"], 4)],
        };
        let err = FtaModel::from_procedure_file(&file).unwrap_err();
        assert!(matches!(
            err,
            FtaError::InvalidTransferInAlias { line: 4, .. }
        ));
    }

    #[test]
    fn fault_tree_collects_transfer_targets_of_its_gates() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(OR_GATE, &["OG", "Lib.Fm"], 2),
            mk_call(TRANSFER_IN_GATE, &["Other.Fm", "OG"], 3),
            mk_call(TRANSFER_IN_GATE, &["Other.Fm", "OG"], 4),
            mk_call(TRANSFER_IN_GATE, &["Third.Fm", "Lib.Fm"], 5),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert_eq!(trees.len(), 1);
        let targets: Vec<(&str, usize)> = trees[0]
            .transfers
            .iter()
            .map(|t| (t.target.as_str(), t.line))
            .collect();
        assert_eq!(targets, vec![("Other.Fm", 3), ("Third.Fm", 5)]);
    }

    #[test]
    fn fault_trees_ignore_dangling_transfer_gate() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.Fm"], 1),
            mk_call(TRANSFER_IN_GATE, &["Other.Fm", "MissingGate"], 2),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert!(trees[0].transfers.is_empty());
    }

    #[test]
    fn fault_trees_reject_transfer_gate_aliasing_first_failure_mode_of_diagram() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM A", "Lib.A"], 1),
            mk_call(OR_GATE, &["OG", "Lib.A"], 2),
            mk_call(TRANSFER_IN_GATE, &["Lib.B", "OG"], 3),
            mk_call(FAILURE_MODE, &["FM B", "Lib.B"], 4),
        ]);
        let err = model.fault_trees("d.puml").unwrap_err();
        assert!(matches!(
            &err,
            FtaError::TransferAliasCollision { diagram, line: 3, alias }
                if diagram == "d.puml" && alias == "Lib.B"
        ));
    }

    #[test]
    fn fault_trees_allow_transfer_gates_sharing_an_alias() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM A", "Lib.A"], 1),
            mk_call(OR_GATE, &["OG1", "Lib.A"], 2),
            mk_call(OR_GATE, &["OG2", "Lib.A"], 3),
            mk_call(TRANSFER_IN_GATE, &["Lib.B", "OG1"], 4),
            mk_call(TRANSFER_IN_GATE, &["Lib.B", "OG2"], 5),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        assert_eq!(trees[0].transfers.len(), 1);
    }

    #[test]
    fn same_diagram_transfer_into_non_first_failure_mode_inherits_root_causes() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM A", "Lib.A"], 1),
            mk_call(OR_GATE, &["OGA", "Lib.A"], 2),
            mk_call(TRANSFER_IN_GATE, &["Lib.B2", "OGA"], 3),
            mk_call(FAILURE_MODE, &["FM B", "Lib.B1", "Lib.B2"], 4),
            mk_call(OR_GATE, &["OGB", "Lib.B1"], 5),
            mk_call(ROOT_CAUSE, &["cause b", "CmB", "OGB"], 6),
        ]);
        let mut trees = model.fault_trees("d.puml").expect("fault trees");
        resolve_transfers(&mut trees).expect("resolve");
        assert_eq!(root_cause_names(&trees[0]), vec!["CmB"]);
        assert_eq!(trees[0].root_causes[0].diagram, "d.puml");
    }

    #[test]
    fn resolve_transfers_inherits_root_causes_of_target_tree() {
        let mut trees = vec![
            transferring(tree("a.puml", &["Lib.A"], &[("CmA", "a", 1)]), &["Lib.B"]),
            tree("b.puml", &["Lib.B"], &[("CmB", "b", 2)]),
        ];
        resolve_transfers(&mut trees).expect("resolve");
        assert_eq!(root_cause_names(&trees[0]), vec!["CmA", "CmB"]);
        assert_eq!(root_cause_names(&trees[1]), vec!["CmB"]);
    }

    #[test]
    fn resolve_transfers_accepts_any_failure_mode_of_the_target_tree() {
        let mut trees = vec![
            transferring(tree("a.puml", &["Lib.A"], &[]), &["Lib.B2"]),
            tree("b.puml", &["Lib.B1", "Lib.B2"], &[("CmB", "b", 2)]),
        ];
        resolve_transfers(&mut trees).expect("resolve");
        assert_eq!(root_cause_names(&trees[0]), vec!["CmB"]);
    }

    #[test]
    fn resolve_transfers_follows_chains_regardless_of_tree_order() {
        let mut trees = vec![
            tree("c.puml", &["Lib.C"], &[("CmC", "c", 3)]),
            transferring(tree("b.puml", &["Lib.B"], &[("CmB", "b", 2)]), &["Lib.C"]),
            transferring(tree("a.puml", &["Lib.A"], &[("CmA", "a", 1)]), &["Lib.B"]),
        ];
        resolve_transfers(&mut trees).expect("resolve");
        assert_eq!(root_cause_names(&trees[0]), vec!["CmC"]);
        assert_eq!(root_cause_names(&trees[1]), vec!["CmB", "CmC"]);
        assert_eq!(root_cause_names(&trees[2]), vec!["CmA", "CmB", "CmC"]);
    }

    #[test]
    fn resolve_transfers_keeps_shared_root_cause_once() {
        let mut trees = vec![
            transferring(
                tree("a.puml", &["Lib.A"], &[("Shared", "s", 1)]),
                &["Lib.B", "Lib.C"],
            ),
            transferring(
                tree("b.puml", &["Lib.B"], &[("Shared", "s", 2)]),
                &["Lib.C"],
            ),
            tree("c.puml", &["Lib.C"], &[("Shared", "s", 3)]),
        ];
        resolve_transfers(&mut trees).expect("resolve");
        assert_eq!(root_cause_names(&trees[0]), vec!["Shared"]);
        assert_eq!(trees[0].root_causes[0].diagram, "a.puml");
    }

    #[test]
    fn resolve_transfers_links_trees_of_the_same_diagram() {
        let mut trees = vec![
            transferring(tree("d.puml", &["Lib.A"], &[]), &["Lib.B"]),
            tree("d.puml", &["Lib.B"], &[("CmB", "b", 2)]),
        ];
        resolve_transfers(&mut trees).expect("resolve");
        assert_eq!(root_cause_names(&trees[0]), vec!["CmB"]);
    }

    #[test]
    fn resolve_transfers_rejects_unknown_target() {
        let mut trees = vec![transferring(
            tree("a.puml", &["Lib.A"], &[("CmA", "a", 1)]),
            &["Lib.Missing"],
        )];
        let err = resolve_transfers(&mut trees).unwrap_err();
        assert!(matches!(
            err,
            FtaError::UnknownTransferTarget { line: 10, .. }
        ));
    }

    #[test]
    fn resolve_transfers_rejects_ambiguous_target() {
        let mut trees = vec![
            transferring(tree("a.puml", &["Lib.A"], &[]), &["Lib.B"]),
            tree("b1.puml", &["Lib.B"], &[("Cm1", "1", 1)]),
            tree("b2.puml", &["Lib.B"], &[("Cm2", "2", 1)]),
        ];
        let err = resolve_transfers(&mut trees).unwrap_err();
        let FtaError::AmbiguousTransferTarget { owners, .. } = err else {
            panic!("expected AmbiguousTransferTarget, got {err:?}");
        };
        assert_eq!(owners, "b1.puml:0, b2.puml:0");
    }

    #[test]
    fn resolve_transfers_rejects_cycle() {
        let mut trees = vec![
            transferring(tree("a.puml", &["Lib.A"], &[]), &["Lib.B"]),
            transferring(tree("b.puml", &["Lib.B"], &[]), &["Lib.C", "Lib.A"]),
            tree("c.puml", &["Lib.C"], &[]),
        ];
        let err = resolve_transfers(&mut trees).unwrap_err();
        let FtaError::TransferCycle { cycle, places } = err else {
            panic!("expected TransferCycle, got {err:?}");
        };
        assert_eq!(cycle, "Lib.A (a.puml:10) -> Lib.B (b.puml:11) -> Lib.A");
        assert_eq!(
            places,
            [("a.puml".to_string(), 10), ("b.puml".to_string(), 11)]
        );
    }

    #[test]
    fn resolve_transfers_rejects_transfer_into_own_tree() {
        let mut trees = vec![transferring(
            tree("a.puml", &["Lib.A1", "Lib.A2"], &[("CmA", "a", 1)]),
            &["Lib.A2"],
        )];
        let err = resolve_transfers(&mut trees).unwrap_err();
        assert!(matches!(err, FtaError::TransferCycle { .. }));
    }

    #[test]
    fn merge_root_causes_unions_failure_modes_for_shared_root_cause() {
        let a = tree(
            "a.puml",
            &["Lib.FmA"],
            &[("Shared", "shared root cause", 1)],
        );
        let b = tree(
            "b.puml",
            &["Lib.FmB"],
            &[("Shared", "shared root cause", 2)],
        );
        let merged = merge_root_causes(&[a, b]).expect("merge");
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].diagram, "a.puml");
        assert_eq!(merged[0].line, 1);
        assert_eq!(
            merged[0].failure_modes,
            vec!["Lib.FmA".to_string(), "Lib.FmB".to_string()]
        );
    }

    #[test]
    fn merge_root_causes_attributes_inherited_root_cause_to_its_origin() {
        let trees = vec![
            transferring(tree("a.puml", &["Lib.A"], &[]), &["Lib.B"]),
            tree("b.puml", &["Lib.B"], &[("CmB", "b", 7)]),
        ];
        let merged = merge_root_causes(&trees).expect("merge");
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].diagram, "b.puml");
        assert_eq!(merged[0].line, 7);
        assert_eq!(
            merged[0].failure_modes,
            vec!["Lib.A".to_string(), "Lib.B".to_string()]
        );
    }

    #[test]
    fn merge_root_causes_rejects_unresolvable_transfer() {
        let trees = vec![transferring(
            tree("a.puml", &["Lib.A"], &[]),
            &["Lib.Missing"],
        )];
        let err = merge_root_causes(&trees).unwrap_err();
        assert!(matches!(err, FtaError::UnknownTransferTarget { .. }));
    }

    #[test]
    fn merge_root_causes_sorts_by_name() {
        let a = tree("a.puml", &["Lib.Fm"], &[("Zed", "z", 1), ("Alpha", "a", 2)]);
        let merged = merge_root_causes(&[a]).expect("merge");
        let names: Vec<&str> = merged.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "Zed"]);
    }

    #[test]
    fn merge_root_causes_errors_on_title_mismatch() {
        let a = tree("a.puml", &["Lib.Fm"], &[("X", "one title", 1)]);
        let b = tree("b.puml", &["Lib.Fm"], &[("X", "different title", 2)]);
        let err = merge_root_causes(&[a, b]).unwrap_err();
        assert!(matches!(err, FtaError::RootCauseTitleMismatch(_)));
    }

    #[test]
    fn a_title_mismatch_is_located_at_both_root_causes() {
        let a = tree("a.puml", &["Lib.Fm"], &[("X", "one title", 1)]);
        let b = tree("b.puml", &["Lib.Fm"], &[("X", "different title", 2)]);

        let finding = merge_root_causes(&[a, b]).unwrap_err().to_finding();

        assert_eq!(
            finding.locations(),
            [
                SourceLocation::new("b.puml", 2),
                SourceLocation::new("a.puml", 1)
            ]
        );
    }

    #[test]
    fn a_transfer_cycle_is_located_at_its_gates() {
        let mut trees = vec![
            transferring(tree("a.puml", &["Lib.A"], &[]), &["Lib.B"]),
            transferring(tree("b.puml", &["Lib.B"], &[]), &["Lib.A"]),
        ];

        let finding = resolve_transfers(&mut trees).unwrap_err().to_finding();

        assert_eq!(
            finding.locations(),
            [
                SourceLocation::new("a.puml", 10),
                SourceLocation::new("b.puml", 10)
            ]
        );
    }

    #[test]
    fn a_macro_without_arguments_is_located_at_its_line() {
        let file = ProcedureFile {
            stmts: vec![mk_call(FAILURE_MODE, &["only name"], 7)],
        };
        let err = FtaModel::from_procedure_file(&file).unwrap_err();

        let findings = err.to_findings_in("d.puml");

        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].locations(), [SourceLocation::new("d.puml", 7)]);
        assert!(findings[0]
            .to_string()
            .starts_with("d.puml: FTA macro $FailureMode at line 7 requires"));
    }

    #[test]
    fn an_error_that_names_its_diagram_is_not_prefixed_with_it_again() {
        let err = FtaError::DanglingRootCause {
            diagram: "d.puml".into(),
            line: 4,
            alias: "rc".into(),
        };

        let findings = err.to_findings_in("d.puml");

        assert_eq!(findings[0].to_string(), err.to_string());
    }

    #[test]
    fn every_error_has_a_well_formed_rule_id() {
        let place = || ("d.puml".to_string(), 1);
        let errors = [
            FtaError::MissingArgs {
                macro_name: "m".into(),
                line: 1,
                expected: 1,
            },
            FtaError::NonStringArg {
                macro_name: "m".into(),
                line: 1,
                index: 0,
            },
            FtaError::InvalidFailureModeFqn {
                line: 1,
                fm_fqn: "x".into(),
            },
            FtaError::InvalidTransferInAlias {
                line: 1,
                alias: "x".into(),
            },
            FtaError::InvalidRootCauseAlias {
                diagram: place().0,
                line: 1,
                alias: "x".into(),
            },
            FtaError::TransferAliasCollision {
                diagram: place().0,
                line: 1,
                alias: "x".into(),
            },
            FtaError::UnknownTransferTarget {
                diagram: place().0,
                line: 1,
                target: "x".into(),
            },
            FtaError::AmbiguousTransferTarget {
                diagram: place().0,
                line: 1,
                target: "x".into(),
                owners: "y".into(),
            },
            FtaError::DuplicateAlias {
                diagram: place().0,
                line: 2,
                first_line: 1,
                alias: "x".into(),
            },
            FtaError::DanglingRootCause {
                diagram: place().0,
                line: 1,
                alias: "x".into(),
            },
            FtaError::DanglingTransferGate {
                diagram: place().0,
                line: 1,
                alias: "x".into(),
            },
            FtaError::TransferCycle {
                cycle: "x".into(),
                places: vec![place()],
            },
            FtaError::Multiple(Vec::new()),
            FtaError::RootCauseTitleMismatch(Box::new(TitleMismatch {
                name: "x".into(),
                first_diagram: "a.puml".into(),
                first_line: 1,
                first_title: "t".into(),
                second_diagram: "b.puml".into(),
                second_line: 2,
                second_title: "u".into(),
            })),
        ];

        for error in &errors {
            let rule = error.to_finding().rule();
            assert!(rule.starts_with("fta."), "{rule}");
            assert!(
                rule.chars()
                    .all(|c| c.is_ascii_lowercase() || c == '-' || c == '.'),
                "{rule}"
            );
        }
    }

    #[test]
    fn render_trlc_stub_emits_package_imports_and_records() {
        let root_causes = vec![RootCauseStub {
            name: "BeOne".into(),
            title: "root \"quoted\"".into(),
            diagram: "d.puml".into(),
            line: 8,
            failure_modes: vec!["Lib.A".into(), "Other.B".into()],
        }];
        let out = render_trlc_stub("MyFta", &root_causes);
        assert!(out.contains("package MyFta"));
        assert!(out.contains("import ScoreReq"));
        assert!(out.contains("import Lib"));
        assert!(out.contains("import Other"));
        assert!(out.contains("ScoreReq.RootCause BeOne {"));
        assert!(out.contains("failure_modes = [Lib.A, Other.B]"));
        assert!(out.contains("root \\\"quoted\\\""));
        assert!(out.contains("diagram = \"d.puml\""));
        assert!(out.contains("line = 8"));
        assert!(!out.contains("FtaFailureMode"));
    }

    #[test]
    fn render_fault_trees_json_lists_what_each_diagram_draws() {
        let model = model_from_stmts(vec![
            mk_call(FAILURE_MODE, &["FM", "Lib.A", "Lib.B"], 1),
            mk_call(OR_GATE, &["OG", "Lib.A"], 2),
            mk_call(ROOT_CAUSE, &["Cause", "Own", "OG"], 3),
            mk_call(TRANSFER_IN_GATE, &["Other.Fm", "OG"], 4),
        ]);
        let trees = model.fault_trees("d.puml").expect("fault trees");
        let json: serde_json::Value =
            serde_json::from_str(&render_fault_trees_json(&trees)).expect("valid JSON");
        assert_eq!(
            json,
            serde_json::json!({
                "version": 1,
                "trees": [{
                    "diagram": "d.puml",
                    "failure_modes": ["Lib.A", "Lib.B"],
                    "root_causes": ["Own"],
                    "transfers": ["Other.Fm"],
                }],
            })
        );
    }

    #[test]
    fn render_trlc_stub_without_root_causes_has_no_imports() {
        let out = render_trlc_stub("MyFta", &[]);
        assert!(out.contains("package MyFta"));
        assert!(!out.contains("import"));
    }
}
