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

use log::error;
use std::collections::HashMap;

use component_diagram::{
    ComponentRelationType, ComponentType, EndpointRole, LogicComponent, LogicRelation,
    SourceLocation,
};
use component_parser::{Arrow, CompPumlDocument, Element, Port, PortType, Relation, Statement};
use diagnostics::{Finding, ToFinding};
use group_resolution::{
    unique_peer_match, ImplicitParentError, NestedCandidate, TopLevelCandidate,
};
use resolver_traits::{DiagramResolver, DiagramSource, GroupResolveError};
use uid_normalization::{
    identity_name, leaf_key, resolve_reference, strip_root_marker, DeclarationScope, IdentityKind,
    InternalScope, Resolution,
};

#[derive(Debug, thiserror::Error)]
pub enum ComponentResolverError {
    #[error("Element Resolver: UnresolvedReference: {reference}")]
    UnresolvedReference {
        reference: String,
        source_location: SourceLocation,
    },

    #[error(
        "Element Resolver: {reference} is the name of an element declared with alias {alias}; \
         refer to it by the alias"
    )]
    NameOfAliasedElement {
        reference: String,
        alias: String,
        source_location: SourceLocation,
    },

    #[error("Element Resolver: AmbiguousReference: {reference} -> {candidates:?}")]
    AmbiguousReference {
        reference: String,
        candidates: Vec<String>,
        source_location: SourceLocation,
    },

    #[error("Duplicate element id: {element_id} (line {line})", line = source_location.line)]
    DuplicateElement {
        element_id: String,
        source_location: SourceLocation,
    },

    #[error("Duplicate alias: {alias} (line {line})", line = source_location.line)]
    DuplicateAlias {
        alias: String,
        source_location: SourceLocation,
    },

    #[error("Unknown element type: {element_type}")]
    UnknownElementType {
        element_type: String,
        source_location: SourceLocation,
    },

    #[error("Element at {source_location:?} has no name")]
    MissingElementIdentity { source_location: SourceLocation },

    #[error(
        "Invalid identifier: {name}{location}: {reason}",
        location = source_location
            .as_ref()
            .map(|location| format!(" (line {})", location.line))
            .unwrap_or_default()
    )]
    InvalidIdentifier {
        name: String,
        reason: String,
        source_location: Option<SourceLocation>,
    },

    #[error("Invalid relationship: {from} -> {to}: {reason}")]
    InvalidRelationship {
        from: String,
        to: String,
        reason: String,
        source_location: SourceLocation,
    },

    #[error("Element Resolver: {0}")]
    ImplicitParent(#[from] ImplicitParentError),

    #[error(
        "Element Resolver: CrossFileRelationSource: {reference} (line {line}) is not declared \
         in the file that writes the relation",
        line = source_location.line
    )]
    CrossFileRelationSource {
        reference: String,
        source_location: SourceLocation,
    },
}

impl ToFinding for ComponentResolverError {
    fn to_finding(&self) -> Finding {
        let (rule, location) = match self {
            Self::UnresolvedReference {
                source_location, ..
            } => (
                "component-resolver.unresolved-reference",
                Some(source_location),
            ),
            Self::NameOfAliasedElement {
                source_location, ..
            } => (
                "component-resolver.name-of-aliased-element",
                Some(source_location),
            ),
            Self::AmbiguousReference {
                source_location, ..
            } => (
                "component-resolver.ambiguous-reference",
                Some(source_location),
            ),
            Self::DuplicateElement {
                source_location, ..
            } => (
                "component-resolver.duplicate-element",
                Some(source_location),
            ),
            Self::DuplicateAlias {
                source_location, ..
            } => ("component-resolver.duplicate-alias", Some(source_location)),
            Self::UnknownElementType {
                source_location, ..
            } => (
                "component-resolver.unknown-element-type",
                Some(source_location),
            ),
            Self::MissingElementIdentity { source_location } => {
                ("component-resolver.unnamed-element", Some(source_location))
            }
            Self::InvalidIdentifier {
                source_location, ..
            } => (
                "component-resolver.invalid-identifier",
                source_location.as_ref(),
            ),
            Self::InvalidRelationship {
                source_location, ..
            } => (
                "component-resolver.invalid-relationship",
                Some(source_location),
            ),
            Self::ImplicitParent(error) => (error.rule(), Some(error.source_location())),
            Self::CrossFileRelationSource {
                source_location, ..
            } => (
                "component-resolver.cross-file-relation-source",
                Some(source_location),
            ),
        };
        Finding::new(rule, self.to_string()).at_all(location)
    }
}

#[derive(Clone)]
struct PendingRelation {
    scope: DeclarationScope,
    relation: Relation,
}

#[derive(Clone)]
struct ArrowAnalysis {
    bare_provided_candidate: bool,
    has_provided_token: bool,
    has_required_token: bool,
    has_direction: bool,
    reverse_direction: bool,
    decor_role: Option<EndpointRole>,
}

struct Endpoint {
    id: String,
    role: Option<EndpointRole>,
    element_type: Option<ComponentType>,
    /// Declared in the file that writes the relation.
    local: bool,
}

struct RelationValidationInput<'a> {
    relation: &'a Relation,
    has_interface_tokens: bool,
    src_is_interface: bool,
    tgt_is_interface: bool,
    src_is_component_role: bool,
    decor_role: Option<EndpointRole>,
    src_port_role: Option<EndpointRole>,
}

type RelationValidationRule = fn(&RelationValidationInput<'_>) -> Option<ComponentResolverError>;

#[derive(Default)]
pub struct ComponentResolver {
    scope: DeclarationScope,
    pub elements: HashMap<String, LogicComponent>, // id -> LogicComponent
    /// Maps port id → parent element id (for relation lifting)
    pub port_parents: HashMap<String, String>,
    /// Maps port id -> parser port type (`port` / `portin` / `portout`)
    pub port_types: HashMap<String, PortType>,
    // reference path -> element id
    element_refs: HashMap<String, String>,
    // leaf (last reference segment) -> every element reference path under it
    element_leaves: HashMap<String, Vec<String>>,
    // same for ports
    port_refs: HashMap<String, String>,
    port_leaves: HashMap<String, Vec<String>>,
    // id of every aliased element or port -> its alias
    aliased: HashMap<String, String>,
    pending_relations: Vec<PendingRelation>,
    // id of a top-level element -> scope it is reparented onto (static group)
    implicit_parents: HashMap<String, InternalScope>,
}

impl ComponentResolver {
    pub fn new() -> Self {
        Self::default()
    }

    fn port_type_to_role(port_type: PortType) -> EndpointRole {
        match port_type {
            PortType::Port => EndpointRole::None,
            PortType::PortIn => EndpointRole::Required,
            PortType::PortOut => EndpointRole::Provided,
        }
    }

    /// Rule C lookup over reference paths.
    fn lookup(
        &self,
        raw: &str,
        refs: &HashMap<String, String>,
        leaves: &HashMap<String, Vec<String>>,
    ) -> Resolution {
        let exists = |path: &str| refs.contains_key(path);
        resolve_reference(&self.scope.reference, raw, exists, exists, |leaf| {
            leaves.get(leaf).cloned().unwrap_or_default()
        })
    }

    /// Rule C lookup over the whole diagram. Elements first; when none
    /// matches, ports, which resolve to their owning element. Returns the
    /// element id and the role of the port the reference named, if any.
    fn resolve_endpoint(
        &self,
        raw: &str,
        at: &SourceLocation,
    ) -> Result<(String, Option<EndpointRole>), ComponentResolverError> {
        let by_element = self.lookup(raw, &self.element_refs, &self.element_leaves);
        let (resolution, via_port) = match by_element {
            Resolution::Unresolved => (self.lookup(raw, &self.port_refs, &self.port_leaves), true),
            found => (found, false),
        };
        let refs = if via_port {
            &self.port_refs
        } else {
            &self.element_refs
        };

        match resolution {
            Resolution::Resolved(path) if via_port => {
                let port = &refs[&path];
                let role = self
                    .port_types
                    .get(port)
                    .copied()
                    .map(Self::port_type_to_role);
                Ok((self.port_parents[port].clone(), role))
            }
            Resolution::Resolved(path) => Ok((refs[&path].clone(), None)),
            Resolution::Ambiguous(paths) => {
                let mut candidates: Vec<String> =
                    paths.iter().map(|path| refs[path].clone()).collect();
                candidates.sort();
                Err(ComponentResolverError::AmbiguousReference {
                    reference: raw.to_string(),
                    candidates,
                    source_location: at.clone(),
                })
            }
            Resolution::Unresolved => Err(self.unresolved(raw, at)),
        }
    }

    /// `raw` names an aliased element by its name instead of its alias, or
    /// nothing at all.
    fn unresolved(&self, raw: &str, at: &SourceLocation) -> ComponentResolverError {
        let exists = |id: &str| self.aliased.contains_key(id);
        let by_name = resolve_reference(&self.scope.id, raw, exists, exists, |leaf| {
            self.aliased
                .keys()
                .filter(|id| leaf_key(id) == leaf)
                .cloned()
                .collect()
        });

        match by_name {
            Resolution::Resolved(id) => ComponentResolverError::NameOfAliasedElement {
                reference: raw.to_string(),
                alias: self.aliased[&id].clone(),
                source_location: at.clone(),
            },
            _ => ComponentResolverError::UnresolvedReference {
                reference: raw.to_string(),
                source_location: at.clone(),
            },
        }
    }
}

// Resolve Relationship
impl ComponentResolver {
    fn arrow_parts(arrow: &Arrow) -> (&str, &str, &str) {
        let left = arrow.left.as_ref().map(|d| d.raw.as_str()).unwrap_or("");
        let right = arrow.right.as_ref().map(|d| d.raw.as_str()).unwrap_or("");
        let middle = arrow
            .middle
            .as_ref()
            .and_then(|m| m.decorator.as_deref())
            .unwrap_or("");
        (left, right, middle)
    }

    // Supported relation syntaxes:
    // - Interface binding: `-` or `--` (with an interface endpoint), `-(`, `--()`
    // - Directed: `-->`, `<--`, `..>`, `<..`
    // - Undirected: `--`, `..`
    fn parse_arrow(relation: &Relation) -> Result<ArrowAnalysis, ComponentResolverError> {
        let (left, right, middle) = Self::arrow_parts(&relation.arrow);
        let line = relation.arrow.line.raw.as_str();

        // Reject the legacy decorator before checking for mixed interface tokens.
        if left == ")" {
            return Err(ComponentResolverError::InvalidRelationship {
                source_location: relation.source_location.clone(),
                from: relation.lhs.clone(),
                to: relation.rhs.clone(),
                reason: "Unsupported interface decorator syntax: use '-', '--', '--()', or '-u-()' (Provided) or '-(' (Required); ')-' and '()--' are rejected".to_string(),
            });
        }

        // Keep unsupported left-side `()` detectable for later validation.
        // Bare dashes are classified using endpoint types in resolve_one_relation.
        let has_provided_token = left == "()" || middle == "()" || right == "()";
        let has_required_token = middle == "(" || right == "(";

        if has_provided_token && has_required_token {
            return Err(ComponentResolverError::InvalidRelationship {
                source_location: relation.source_location.clone(),
                from: relation.lhs.clone(),
                to: relation.rhs.clone(),
                reason: "Mixed interface decorators are not allowed: cannot combine provided '()' with required '(' in one relation"
                    .to_string(),
            });
        }

        // A lollipop line may carry a direction hint, which adds a second dash
        // segment: `-up-()` or `-u-(`.  The line field then contains `"--"` instead
        // of `"-"`.  Direction is visual-only and does not affect semantics.
        let is_lollipop_line = line.chars().all(|c| c == '-') && !line.is_empty();

        let bare_provided_candidate =
            left.is_empty() && middle.is_empty() && right.is_empty() && is_lollipop_line;

        // With a layout direction, the provided decorator must follow the line:
        // `-up-()` is valid, but `-up()-` is not.
        let has_layout_direction = relation
            .arrow
            .middle
            .as_ref()
            .is_some_and(|middle| middle.direction.is_some());
        let is_generic_lollipop_provided = is_lollipop_line
            && left.is_empty()
            && ((middle == "()" && right.is_empty() && !has_layout_direction)
                || (middle.is_empty() && right == "()"));
        let is_required = is_lollipop_line
            && left.is_empty()
            && ((middle == "(" && right.is_empty()) || (middle.is_empty() && right == "("));

        let decor_role = if is_generic_lollipop_provided {
            Some(EndpointRole::Provided)
        } else if is_required {
            Some(EndpointRole::Required)
        } else {
            None
        };

        let has_direction = left.contains('<') || right.contains('>');
        let reverse_direction = left.contains('<') && !right.contains('>');

        Ok(ArrowAnalysis {
            bare_provided_candidate,
            has_provided_token,
            has_required_token,
            has_direction,
            reverse_direction,
            decor_role,
        })
    }

    fn infer_relation_type(parsed_arrow: &ArrowAnalysis) -> ComponentRelationType {
        if parsed_arrow.decor_role.is_some() {
            ComponentRelationType::InterfaceBinding
        } else if parsed_arrow.has_direction {
            ComponentRelationType::Dependency
        } else {
            ComponentRelationType::Association
        }
    }

    /// Resolves `raw` in this file, then in `peers` if this file does not know it.
    fn resolve_ref_with_metadata(
        &self,
        raw: &str,
        at: &SourceLocation,
        peers: &[&ComponentResolver],
    ) -> Result<Endpoint, ComponentResolverError> {
        let error = match self.resolve_endpoint(raw, at) {
            Ok((id, role)) => {
                let element_type = self.elements.get(&id).map(|e| e.element_type);
                return Ok(Endpoint {
                    id,
                    role,
                    element_type,
                    local: true,
                });
            }
            Err(error @ ComponentResolverError::UnresolvedReference { .. }) => error,
            Err(error) => return Err(error),
        };

        let matches = peers.iter().filter_map(|peer| {
            let (id, role) = peer.resolve_endpoint(raw, at).ok()?;
            let element_type = peer.elements.get(&id).map(|e| e.element_type);
            Some((id, (role, element_type)))
        });
        let found = unique_peer_match(matches).map_err(|candidates| {
            ComponentResolverError::AmbiguousReference {
                reference: raw.to_string(),
                candidates,
                source_location: at.clone(),
            }
        })?;
        match found {
            Some((id, (role, element_type))) => Ok(Endpoint {
                id,
                role,
                element_type,
                local: false,
            }),
            None => {
                error!("Unresolved reference: {}", raw);
                Err(error)
            }
        }
    }

    fn validate_relation_constraints(
        &self,
        input: &RelationValidationInput<'_>,
    ) -> Result<(), ComponentResolverError> {
        let rules: [RelationValidationRule; 5] = [
            Self::rule_require_exactly_one_interface_endpoint,
            Self::rule_disallow_interface_to_interface,
            Self::rule_require_component_endpoint_for_binding,
            Self::rule_disallow_generic_decor_with_direction,
            Self::rule_port_role_consistency,
        ];

        for rule in rules {
            if let Some(err) = rule(input) {
                return Err(err);
            }
        }

        Ok(())
    }

    fn rule_require_exactly_one_interface_endpoint(
        input: &RelationValidationInput<'_>,
    ) -> Option<ComponentResolverError> {
        if input.has_interface_tokens && !input.src_is_interface && !input.tgt_is_interface {
            return Some(ComponentResolverError::InvalidRelationship {
                source_location: input.relation.source_location.clone(),
                from: input.relation.lhs.clone(),
                to: input.relation.rhs.clone(),
                reason: "Interface decorators '-', '--', '-(', and '--()' require exactly one Interface endpoint"
                    .to_string(),
            });
        }
        None
    }

    fn rule_disallow_interface_to_interface(
        input: &RelationValidationInput<'_>,
    ) -> Option<ComponentResolverError> {
        if input.has_interface_tokens && input.src_is_interface && input.tgt_is_interface {
            return Some(ComponentResolverError::InvalidRelationship {
                source_location: input.relation.source_location.clone(),
                from: input.relation.lhs.clone(),
                to: input.relation.rhs.clone(),
                reason: "Interface decorators '-', '--', '-(', and '--()' are not allowed between two interfaces"
                    .to_string(),
            });
        }
        None
    }

    fn rule_require_component_endpoint_for_binding(
        input: &RelationValidationInput<'_>,
    ) -> Option<ComponentResolverError> {
        if input.has_interface_tokens
            && input.decor_role.is_some()
            && (!input.src_is_component_role || !input.tgt_is_interface)
        {
            return Some(ComponentResolverError::InvalidRelationship {
                source_location: input.relation.source_location.clone(),
                from: input.relation.lhs.clone(),
                to: input.relation.rhs.clone(),
                reason:
                    "Interface bindings require an Interface and a Component or a Package stereotyped as 'component' or 'SEooC' (directly or through its port). Only explicit forms ('--()' or '-(') require the Interface on the right"
                        .to_string(),
            });
        }
        None
    }

    fn rule_disallow_generic_decor_with_direction(
        input: &RelationValidationInput<'_>,
    ) -> Option<ComponentResolverError> {
        if input.has_interface_tokens
            && input.decor_role.is_none()
            && (input.src_is_interface || input.tgt_is_interface)
        {
            return Some(ComponentResolverError::InvalidRelationship {
                source_location: input.relation.source_location.clone(),
                from: input.relation.lhs.clone(),
                to: input.relation.rhs.clone(),
                reason: "Unsupported interface decorator syntax: use '-', '--', '--()', or '-u-()' (Provided) or '-(' (Required); ')-' and '()--' are rejected"
                    .to_string(),
            });
        }
        None
    }
    fn rule_port_role_consistency(
        input: &RelationValidationInput<'_>,
    ) -> Option<ComponentResolverError> {
        if let (Some(port_role), Some(decor_role)) = (input.src_port_role, input.decor_role) {
            if port_role != EndpointRole::None && port_role != decor_role {
                return Some(ComponentResolverError::InvalidRelationship {
                    source_location: input.relation.source_location.clone(),
                    from: input.relation.lhs.clone(),
                    to: input.relation.rhs.clone(),
                    reason: format!(
                        "Source endpoint role mismatch: port role {:?} conflicts with decorator role {:?}",
                        port_role, decor_role
                    ),
                });
            }
        }

        None
    }

    fn resolve_one_relation(
        &mut self,
        relation: &Relation,
        peers: &[&ComponentResolver],
    ) -> Result<(), ComponentResolverError> {
        let mut source =
            self.resolve_ref_with_metadata(&relation.lhs, &relation.source_location, peers)?;
        let mut target =
            self.resolve_ref_with_metadata(&relation.rhs, &relation.source_location, peers)?;

        let mut parsed_arrow = Self::parse_arrow(relation)?;
        if parsed_arrow.reverse_direction {
            std::mem::swap(&mut source, &mut target);
        }

        let source_is_interface = source.element_type == Some(ComponentType::Interface);
        let target_is_interface = target.element_type == Some(ComponentType::Interface);
        let is_bare_interface_binding =
            parsed_arrow.bare_provided_candidate && (source_is_interface || target_is_interface);

        // Bare solid lines involving an interface denote a provided binding.
        if is_bare_interface_binding {
            parsed_arrow.decor_role = Some(EndpointRole::Provided);
            parsed_arrow.has_provided_token = true;
        }

        // Normalize bare bindings to component -> interface before checking ownership.
        // Keep interface -> interface unchanged so validation rejects it.
        if is_bare_interface_binding && source_is_interface && !target_is_interface {
            std::mem::swap(&mut source, &mut target);
        }

        // An undirected relation has no source: the local endpoint owns it.
        if !source.local
            && target.local
            && !parsed_arrow.has_direction
            && parsed_arrow.decor_role.is_none()
        {
            std::mem::swap(&mut source, &mut target);
        }

        if !source.local {
            return Err(ComponentResolverError::CrossFileRelationSource {
                reference: source.id,
                source_location: relation.source_location.clone(),
            });
        }

        let Endpoint {
            id: src_fqn,
            role: src_port_role,
            element_type: src_type,
            ..
        } = source;
        let Endpoint {
            id: tgt_fqn,
            element_type: tgt_type,
            ..
        } = target;

        let src_is_interface = matches!(src_type, Some(ComponentType::Interface));
        let tgt_is_interface = matches!(tgt_type, Some(ComponentType::Interface));
        let src_is_component = matches!(src_type, Some(ComponentType::Component));
        let src_is_package = matches!(src_type, Some(ComponentType::Package));
        let src_stereotype = self
            .elements
            .get(&src_fqn)
            .and_then(|e| e.stereotype.as_deref());
        let src_is_component_role = src_is_component
            || (src_is_package && matches!(src_stereotype, Some("SEooC") | Some("component")));

        let validation_input = RelationValidationInput {
            relation,
            has_interface_tokens: parsed_arrow.has_provided_token
                || parsed_arrow.has_required_token,
            src_is_interface,
            tgt_is_interface,
            src_is_component_role,
            decor_role: parsed_arrow.decor_role,
            src_port_role,
        };

        self.validate_relation_constraints(&validation_input)?;

        let relation_type = Self::infer_relation_type(&parsed_arrow);

        let source_role = if relation_type == ComponentRelationType::InterfaceBinding {
            // Guard-only invariant check: InterfaceBinding should always carry a decorator role.
            // If this panics, resolver invariants have been broken by upstream logic changes.
            parsed_arrow
                .decor_role
                .expect("Invariant: InterfaceBinding requires decorator role")
        } else {
            EndpointRole::None
        };

        let source_element = self.elements.get_mut(&src_fqn).ok_or_else(|| {
            // A port whose owner is not declared.
            ComponentResolverError::UnresolvedReference {
                reference: src_fqn.clone(),
                source_location: relation.source_location.clone(),
            }
        })?;

        let duplicate = source_element.relations.iter().any(|existing| {
            existing.target == tgt_fqn
                && existing.relation_type == relation_type
                && existing.source_role == source_role
        });

        if duplicate {
            return Ok(());
        }

        source_element.relations.push(LogicRelation {
            target: tgt_fqn,
            annotation: relation.description.clone(),
            relation_type,
            source_role,
            source_location: relation.source_location.clone(),
        });

        Ok(())
    }

    fn resolve_pending_relations(
        &mut self,
        peers: &[&ComponentResolver],
    ) -> Result<(), ComponentResolverError> {
        let pending_relations = std::mem::take(&mut self.pending_relations);

        for relation in pending_relations {
            let saved_scope = std::mem::replace(&mut self.scope, relation.scope);
            let res = self.resolve_one_relation(&relation.relation, peers);
            self.scope = saved_scope;
            res?;
        }

        Ok(())
    }
}

impl DiagramResolver for ComponentResolver {
    type Document = CompPumlDocument;
    type Output = HashMap<String, LogicComponent>;
    type Error = ComponentResolverError;

    fn resolve(&mut self, document: &CompPumlDocument) -> Result<Self::Output, Self::Error> {
        self.scope = DeclarationScope::default();
        self.elements.clear();
        self.port_parents.clear();
        self.port_types.clear();
        self.element_refs.clear();
        self.element_leaves.clear();
        self.port_refs.clear();
        self.port_leaves.clear();
        self.aliased.clear();
        self.pending_relations.clear();
        self.implicit_parents.clear();

        for stmt in &document.statements {
            self.visit_statement(stmt)?;
        }

        self.resolve_pending_relations(&[])?;

        Ok(self.elements.clone())
    }

    /// Resolves the files of one `static` view together: see
    /// [`group_resolution`] for reparenting; a relation endpoint unknown to its
    /// own file resolves in the other files, but a relation source must be local.
    ///
    /// Returns one element map per document, holding only what it declares.
    fn resolve_group(
        documents: &[DiagramSource<'_, CompPumlDocument>],
    ) -> Result<Vec<Self::Output>, GroupResolveError<Self::Error>> {
        let mut resolvers: Vec<ComponentResolver> = Self::discover_implicit_parents(documents)?
            .into_iter()
            .map(|implicit_parents| ComponentResolver {
                implicit_parents,
                ..ComponentResolver::default()
            })
            .collect();

        for (resolver, document) in resolvers.iter_mut().zip(documents) {
            for statement in &document.document.statements {
                resolver
                    .visit_statement(statement)
                    .map_err(|source| GroupResolveError::in_file(document.name, source))?;
            }
        }

        for (index, document) in documents.iter().enumerate().take(resolvers.len()) {
            let (before, rest) = resolvers.split_at_mut(index);
            let (current, after) = rest.split_first_mut().expect("index is in range");
            let peers: Vec<&ComponentResolver> = before.iter().chain(after.iter()).collect();
            current
                .resolve_pending_relations(&peers)
                .map_err(|source| GroupResolveError::in_file(document.name, source))?;
        }

        Ok(resolvers
            .into_iter()
            .map(|resolver| resolver.elements)
            .collect())
    }
}

impl ComponentResolver {
    fn visit_statement(&mut self, statement: &Statement) -> Result<(), ComponentResolverError> {
        match statement {
            Statement::Element(element) => {
                self.visit_element(element)?;
                Ok(())
            }
            Statement::Port(port) => self.visit_port(port),
            Statement::Relation(relation) => {
                self.pending_relations.push(PendingRelation {
                    scope: self.scope.clone(),
                    relation: relation.clone(),
                });
                Ok(())
            }
        }
    }
}

impl ComponentResolver {
    fn visit_port(&mut self, port: &Port) -> Result<(), ComponentResolverError> {
        let text = match Self::identity(&port.name, Some(&port.source_location)) {
            Ok(text) => text,
            // a top-level port is no entity, its name is never an identity
            Err(_) if self.scope.id.is_empty() => return Ok(()),
            Err(error) => return Err(error),
        };
        let declared = self.scope.declare(&text, port.alias.as_deref());
        let fqn = declared.id.id();

        let parent = declared.id.parent();
        if parent.is_empty() {
            // Top-level ports are pure connectors/aliases, not entities — ignore them.
            // Use `interface` to declare a top-level interface as a first-class entity.
            return Ok(());
        }

        // Nested port: record port id -> parent id for relation lifting.
        let reference = declared.reference.id();
        self.check_unique(&fqn, &reference, &port.source_location)?;
        self.port_types.insert(fqn.clone(), port.port_type);
        self.port_leaves
            .entry(leaf_key(&reference))
            .or_default()
            .push(reference.clone());
        self.port_refs.insert(reference, fqn.clone());
        if let Some(alias) = &port.alias {
            self.aliased.insert(fqn.clone(), alias.clone());
        }
        self.port_parents.insert(fqn, parent.id());
        Ok(())
    }

    /// An id or reference path may belong to one element or port only.
    fn check_unique(
        &self,
        id: &str,
        reference: &str,
        source_location: &SourceLocation,
    ) -> Result<(), ComponentResolverError> {
        if self.elements.contains_key(id) || self.port_parents.contains_key(id) {
            return Err(ComponentResolverError::DuplicateElement {
                element_id: id.to_string(),
                source_location: source_location.clone(),
            });
        }
        if self.element_refs.contains_key(reference) || self.port_refs.contains_key(reference) {
            return Err(ComponentResolverError::DuplicateAlias {
                alias: leaf_key(reference),
                source_location: source_location.clone(),
            });
        }
        Ok(())
    }

    fn identity(
        name: &str,
        source_location: Option<&SourceLocation>,
    ) -> Result<String, ComponentResolverError> {
        identity_name(name, IdentityKind::Other).map_err(|error| {
            ComponentResolverError::InvalidIdentifier {
                name: name.to_string(),
                reason: error.reason().to_string(),
                source_location: source_location.cloned(),
            }
        })
    }

    fn visit_element(&mut self, element: &Element) -> Result<(), ComponentResolverError> {
        let name = element.identity.name.as_deref().ok_or_else(|| {
            ComponentResolverError::MissingElementIdentity {
                source_location: element.identity.source_location.clone(),
            }
        })?;
        let text = Self::identity(name, Some(&element.identity.source_location))?;

        let mut declared = self.scope.declare(&text, element.identity.alias.as_deref());
        if self.scope.id.is_empty() {
            // Only the id path moves; the reference path stays file-local.
            if let Some(parent) = self.implicit_parents.get(&declared.id.id()) {
                declared.id = parent.child(&declared.id.id());
            }
        }
        let fqn = declared.id.id();
        let reference = declared.reference.id();
        self.check_unique(&fqn, &reference, &element.identity.source_location)?;

        let parent = declared.id.parent();
        let parent_id = (!parent.is_empty()).then(|| parent.id());

        let logic = LogicComponent {
            id: fqn.clone(),
            name: Some(strip_root_marker(&text).to_string()),
            alias: element.identity.alias.clone(),
            source_location: element.identity.source_location.clone(),
            parent_id,
            element_type: parse_kind(
                &element.identity.element_kind,
                &element.identity.source_location,
            )?,
            stereotype: element.identity.stereotype.clone(),
            relations: Vec::new(),
        };

        self.elements.insert(fqn.clone(), logic);
        self.element_leaves
            .entry(leaf_key(&reference))
            .or_default()
            .push(reference.clone());
        self.element_refs.insert(reference, fqn.clone());
        if let Some(alias) = &element.identity.alias {
            self.aliased.insert(fqn, alias.clone());
        }

        let outer = std::mem::replace(&mut self.scope, declared);

        for stmt in &element.statements {
            self.visit_statement(stmt)?;
        }

        self.scope = outer;

        Ok(())
    }
}

/// Two declarations are the same element when name, type and stereotype match.
type ElementKind = (ComponentType, Option<String>);

// Static group: implicit reparenting.
impl ComponentResolver {
    /// Per file, the scope each top-level element is reparented onto.
    fn discover_implicit_parents(
        documents: &[DiagramSource<'_, CompPumlDocument>],
    ) -> Result<Vec<HashMap<String, InternalScope>>, GroupResolveError<ComponentResolverError>>
    {
        let mut top_level = Vec::new();
        let mut nested = Vec::new();
        for (file_idx, document) in documents.iter().enumerate() {
            Self::collect_implicit_parent_candidates(
                &document.document.statements,
                &DeclarationScope::default(),
                None,
                file_idx,
                &mut top_level,
                &mut nested,
            );
        }

        let names: Vec<&str> = documents.iter().map(|document| document.name).collect();
        group_resolution::discover_implicit_parents(&top_level, &nested, &names).map_err(|error| {
            GroupResolveError::in_file(
                names[error.file_idx()],
                ComponentResolverError::ImplicitParent(error),
            )
        })
    }

    fn collect_implicit_parent_candidates(
        statements: &[Statement],
        scope: &DeclarationScope,
        root_id: Option<&str>,
        file_idx: usize,
        top_level: &mut Vec<TopLevelCandidate<ElementKind>>,
        nested: &mut Vec<NestedCandidate<ElementKind>>,
    ) {
        for statement in statements {
            let Statement::Element(element) = statement else {
                continue;
            };
            // Elements the declaration pass rejects are reported there.
            let Some(name) = element.identity.name.as_deref() else {
                continue;
            };
            let (Ok(element_type), Ok(text)) = (
                parse_kind(
                    &element.identity.element_kind,
                    &element.identity.source_location,
                ),
                Self::identity(name, None),
            ) else {
                continue;
            };
            let rooted = strip_root_marker(&text) != text;
            let declared = scope.declare(&text, element.identity.alias.as_deref());
            let id = declared.id.id();
            let stereotype = element.identity.stereotype.clone();

            let root = match root_id {
                None => {
                    top_level.push(TopLevelCandidate {
                        id: id.clone(),
                        file_idx,
                        kind: (element_type, stereotype),
                        has_body: !element.statements.is_empty(),
                        rooted,
                        source_location: element.identity.source_location.clone(),
                    });
                    id
                }
                // an absolute name is not nested under its parent
                Some(_) if rooted => continue,
                Some(root) => {
                    nested.push(NestedCandidate {
                        id,
                        own: InternalScope::from_path(&text).id(),
                        parent_scope: scope.id.clone(),
                        root_id: root.to_string(),
                        file_idx,
                        kind: (element_type, stereotype),
                    });
                    root.to_string()
                }
            };

            Self::collect_implicit_parent_candidates(
                &element.statements,
                &declared,
                Some(&root),
                file_idx,
                top_level,
                nested,
            );
        }
    }
}

const ELEMENT_TYPE_TABLE: &[(&str, ComponentType)] = &[
    ("artifact", ComponentType::Artifact),
    ("actor", ComponentType::Actor),
    ("agent", ComponentType::Agent),
    ("boundary", ComponentType::Boundary),
    ("card", ComponentType::Card),
    ("cloud", ComponentType::Cloud),
    ("component", ComponentType::Component),
    ("control", ComponentType::Control),
    ("database", ComponentType::Database),
    ("entity", ComponentType::Entity),
    ("file", ComponentType::File),
    ("folder", ComponentType::Folder),
    ("frame", ComponentType::Frame),
    ("hexagon", ComponentType::Hexagon),
    ("interface", ComponentType::Interface),
    ("node", ComponentType::Node),
    ("package", ComponentType::Package),
    ("queue", ComponentType::Queue),
    ("rectangle", ComponentType::Rectangle),
    ("stack", ComponentType::Stack),
    ("storage", ComponentType::Storage),
    ("usecase", ComponentType::Usecase),
];

pub fn parse_kind(raw: &str, at: &SourceLocation) -> Result<ComponentType, ComponentResolverError> {
    ELEMENT_TYPE_TABLE
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(raw))
        .map(|(_, v)| *v)
        .ok_or_else(|| ComponentResolverError::UnknownElementType {
            element_type: raw.into(),
            source_location: at.clone(),
        })
}
