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

use std::collections::{HashMap, HashSet};

use crate::{invalid, model::Model};
use component_diagram::{
    ComponentRelationType, ComponentType, EndpointRole, LogicComponent, LogicRelation,
};
use diagnostics::ToolError;
use sysmlv2_model::json::ElementRef;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    ArchitectureDesign,
    Seooc,
    Component,
    Unit,
    PublicApi,
    InternalApi,
}

const MARKERS: [(&str, Kind); 6] = [
    ("ArchitectureDesignSCORE", Kind::ArchitectureDesign),
    ("SEooCSCORE", Kind::Seooc),
    ("ComponentSCORE", Kind::Component),
    ("UnitSCORE", Kind::Unit),
    ("PublicApiPortSCORE", Kind::PublicApi),
    ("InternalApiPortSCORE", Kind::InternalApi),
];

struct Converter<'a> {
    /// SDK session and model queries.
    model: &'a mut Model,
    /// SDK element handles for SCORE markers and their corresponding kinds.
    markers: Vec<(ElementRef, Kind)>,
    /// Generated nodes keyed by fully qualified ID.
    components: HashMap<String, LogicComponent>,
    pending_ports: Vec<(ElementRef, String)>,
    pending_connections: Vec<(ElementRef, String)>,
}

impl<'a> Converter<'a> {
    fn new(model: &'a mut Model) -> Result<Self, ToolError> {
        let package = model
            .session
            .resolved()
            .resolve_qualified("SCOREArchitectureDefinitions")
            .ok_or_else(|| invalid("Library must contain SCOREArchitectureDefinitions"))?;
        let members = model.session.resolved_ref().owned_members(package);
        let mut markers = Vec::new();
        for (name, kind) in MARKERS {
            let definitions: Vec<_> = members
                .iter()
                .copied()
                .filter(|e| model.session.resolved_ref().element_name(*e) == Some(name))
                .collect();
            let [definition] = definitions.as_slice() else {
                return Err(invalid(format!("Invalid or missing SCORE marker {name}")));
            };
            let metaclass = match kind {
                Kind::PublicApi | Kind::InternalApi => "PortDefinition",
                Kind::ArchitectureDesign | Kind::Seooc | Kind::Component | Kind::Unit => {
                    "PartDefinition"
                }
            };
            if model.kind(*definition) != metaclass {
                return Err(invalid(format!("Invalid SCORE marker {name}")));
            }
            markers.push((*definition, kind));
        }
        Ok(Self {
            model,
            markers,
            components: HashMap::new(),
            pending_ports: Vec::new(),
            pending_connections: Vec::new(),
        })
    }

    fn classify(&mut self, definition: ElementRef) -> Result<Option<Kind>, ToolError> {
        self.model.complete_inheritance(definition)?;
        let kinds: Vec<_> = self
            .markers
            .iter()
            .filter_map(|(marker, kind)| {
                self.model
                    .session
                    .resolved()
                    .conforms(definition, *marker)
                    .then_some(*kind)
            })
            .collect();
        match kinds.as_slice() {
            [] => Ok(None),
            [kind] => Ok(Some(*kind)),
            _ => Err(invalid("Conflicting SCORE classifications")),
        }
    }

    fn insert(&mut self, node: LogicComponent) -> Result<(), ToolError> {
        if let Some(previous) = self.components.get(&node.id) {
            if previous != &node {
                return Err(invalid(format!(
                    "Duplicate architecture path {:?}",
                    node.id
                )));
            }
        } else {
            self.components.insert(node.id.clone(), node);
        }
        Ok(())
    }

    fn add_packages(&mut self, e: ElementRef) -> Result<Option<String>, ToolError> {
        let mut parent = None;
        for package in self.model.package_owners(e)? {
            parent = Some(if self.model.kind(package) == "PartUsage" {
                let id = path(parent.as_deref(), &self.model.name(package)?);
                if !self.components.contains_key(&id) {
                    return Err(invalid(
                        "Interface owner is not an expanded architectural part",
                    ));
                }
                id
            } else {
                self.add_package(package, parent)?
            });
        }
        Ok(parent)
    }

    fn add_package(
        &mut self,
        namespace: ElementRef,
        parent: Option<String>,
    ) -> Result<String, ToolError> {
        let name = self.model.name(namespace)?;
        let id = path(parent.as_deref(), &name);
        self.insert(LogicComponent {
            id: id.clone(),
            name: Some(name),
            alias: None,
            parent_id: parent,
            element_type: ComponentType::Package,
            stereotype: None,
            relations: Vec::new(),
            source_location: self.model.source(namespace)?,
        })?;
        Ok(id)
    }

    fn port_contract(&mut self, port: ElementRef) -> Result<(ElementRef, EndpointRole), ToolError> {
        self.model.name(port)?;
        self.model.reject_redefinition(port)?;
        let types = self.model.session.resolved().typings(port);
        let [typed] = types.as_slice() else {
            return Err(invalid("Port must have exactly one port definition"));
        };
        let (definition, role) = match self.model.kind(*typed) {
            "PortDefinition" => (*typed, EndpointRole::Provided),
            "ConjugatedPortDefinition" => {
                let original = self.model.reference(*typed, "originalPortDefinition")?;
                if self.model.kind(original) != "PortDefinition" {
                    return Err(invalid(
                        "Conjugated typing must reference an ordinary PortDefinition",
                    ));
                }
                (original, EndpointRole::Required)
            }
            kind => return Err(invalid(format!("Port has unsupported typing {kind}"))),
        };
        Ok((definition, role))
    }

    fn interface_binding(&mut self, port: ElementRef, owner: &str) -> Result<(), ToolError> {
        let (definition, role) = self.port_contract(port)?;
        let kind = self.classify(definition)?;
        if !matches!(kind, Some(Kind::PublicApi | Kind::InternalApi)) {
            return Err(invalid("Port must specialize a SCORE API port type"));
        }
        if self
            .model
            .session
            .resolved_ref()
            .owned_relationships(port)
            .iter()
            .any(|relationship| self.model.kind(*relationship) == "FeatureMembership")
        {
            return Err(invalid("Port usage features are not supported"));
        }
        // TODO: Decide whether public bindings must be restricted to SEooC owners.
        if kind == Some(Kind::PublicApi)
            && self
                .components
                .get(owner)
                .and_then(|n| n.stereotype.as_deref())
                != Some("SEooC")
        {
            return Err(invalid("Public port must belong to a SEooC"));
        }
        let id = self.interface_definition(definition, kind == Some(Kind::InternalApi))?;
        let relation = LogicRelation {
            target: id,
            annotation: None,
            relation_type: ComponentRelationType::InterfaceBinding,
            source_role: role,
            source_location: self.model.source(port)?,
        };
        let node = self
            .components
            .get_mut(owner)
            .expect("Expanded owner exists");
        if !node
            .relations
            .iter()
            .any(|r| r.target == relation.target && r.source_role == relation.source_role)
        {
            node.relations.push(relation);
        }
        Ok(())
    }

    fn interface_definition(
        &mut self,
        definition: ElementRef,
        internal: bool,
    ) -> Result<String, ToolError> {
        let mut owners = self.model.declaration_owners(definition);
        for e in owners.drain(..) {
            if self
                .model
                .session
                .resolved_ref()
                .owned_relationships(e)
                .iter()
                .any(|r| {
                    self.model.kind(*r) == "Redefinition"
                        || (!internal && self.model.kind(*r) == "FeatureMembership")
                })
            {
                return Err(invalid(
                    "Public interface features or redefinitions are not supported",
                ));
            }
        }
        let qualified = self
            .model
            .session
            .resolved()
            .element_qualified_name(definition)
            .ok_or_else(|| invalid("Interface definition has no qualified name"))?;
        for other in self
            .model
            .session
            .resolved_ref()
            .elements_of_metaclass("PortDefinition")
        {
            if other != definition
                && self
                    .model
                    .session
                    .resolved()
                    .element_qualified_name(other)
                    .as_deref()
                    == Some(&qualified)
            {
                return Err(invalid(format!(
                    "Ambiguous public interface name {qualified:?}"
                )));
            }
        }
        let name = self.model.name(definition)?;
        let parent = self.add_packages(definition)?;
        let id = path(parent.as_deref(), &name);
        self.insert(LogicComponent {
            id: id.clone(),
            name: Some(name),
            alias: None,
            parent_id: parent,
            element_type: ComponentType::Interface,
            stereotype: None,
            relations: Vec::new(),
            source_location: self.model.source(definition)?,
        })?;
        Ok(id)
    }

    // Validates connect statements but generates no metamodel elements for them.
    fn connection(&mut self, connection: ElementRef, owner: Option<&str>) -> Result<(), ToolError> {
        self.model.reject_redefinition(connection)?;
        let ends = self
            .model
            .session
            .resolved()
            .connector_end_targets(connection);
        let [left, right] = ends.as_slice() else {
            return Err(invalid(
                "Connection must have exactly two resolved port ends",
            ));
        };
        let mut contracts = Vec::new();
        for end in [left, right] {
            if end.spelling.is_some() || end.chain.len() < 2 {
                return Err(invalid("Connection must reference a contained part's port"));
            }
            let (port, parts) = end.chain.split_last().expect("Nonempty connection chain");
            // TODO: Resolve namespace-qualified endpoints by SDK identity, not the connection owner's scope.
            let mut id = owner.map(str::to_owned);
            for part in parts {
                if self.model.kind(*part) != "PartUsage" {
                    return Err(invalid("Connection path must contain only part usages"));
                }
                id = Some(path(id.as_deref(), &self.model.name(*part)?));
            }
            if self.model.kind(*port) != "PortUsage" {
                return Err(invalid("Connection endpoint must be a port"));
            }
            let (definition, role) = self.port_contract(*port)?;
            if self.classify(definition)? != Some(Kind::InternalApi) {
                return Err(invalid("Connection must bind internal API ports"));
            }
            let interface = self
                .model
                .session
                .resolved()
                .element_qualified_name(definition)
                .ok_or_else(|| invalid("Connection interface has no qualified name"))?
                .replace("::", ".");
            let id = id.expect("Connection chain contains at least one part");
            if !self.components.get(&id).is_some_and(|node| {
                node.relations
                    .iter()
                    .any(|relation| relation.target == interface && relation.source_role == role)
            }) {
                return Err(invalid(
                    "Connection endpoint has no exported interface binding",
                ));
            }
            contracts.push((definition, role));
        }
        if contracts[0].0 != contracts[1].0 || contracts[0].1 == contracts[1].1 {
            return Err(invalid(
                "Connection requires the same API contract with opposite port roles",
            ));
        }
        Ok(())
    }

    fn expand(
        &mut self,
        usage: ElementRef,
        parent: Option<String>,
        active: &mut HashSet<ElementRef>,
    ) -> Result<(), ToolError> {
        let entry = active.is_empty();
        let definition = self.model.definition(usage)?;
        if !active.insert(usage) || definition.is_some_and(|definition| !active.insert(definition))
        {
            return Err(invalid("Recursive part composition"));
        }
        if !entry && self.model.session.resolved_ref().is_composite(usage) != Some(true) {
            return Err(invalid("Part must be composite"));
        }
        let name = self.model.name(usage)?;
        let kind = self.classify(usage)?;
        let id = path(parent.as_deref(), &name);
        let (element_type, stereotype) = match kind {
            // TODO: Decide whether to retain architecture designs as packages or omit them.
            Some(Kind::ArchitectureDesign) => (ComponentType::Package, None),
            Some(Kind::Seooc) => (ComponentType::Package, Some("SEooC")),
            Some(Kind::Component) => (ComponentType::Component, Some("component")),
            Some(Kind::Unit) => (ComponentType::Component, Some("unit")),
            None => (ComponentType::Component, None),
            _ => return Err(invalid("Unsupported part classification")),
        };
        if self.components.contains_key(&id) {
            return Err(invalid(format!("Duplicate architecture path {id:?}")));
        }
        self.insert(LogicComponent {
            id: id.clone(),
            name: Some(name),
            // TODO: Support SysML short names as metamodel aliases.
            alias: None,
            parent_id: parent,
            element_type,
            stereotype: stereotype.map(str::to_owned),
            relations: Vec::new(),
            source_location: self.model.source(usage)?,
        })?;
        let children = self.model.children(usage, definition)?;
        for child in children {
            if self.model.kind(child) == "ConnectionUsage" {
                self.pending_connections.push((child, id.clone()));
                continue;
            }
            if self.model.kind(child) == "PortUsage" {
                if kind == Some(Kind::ArchitectureDesign) {
                    return Err(invalid(
                        "Architecture design containers cannot own public ports",
                    ));
                }
                self.pending_ports.push((child, id.clone()));
            } else {
                self.expand(child, Some(id.clone()), active)?;
            }
        }
        if let Some(definition) = definition {
            active.remove(&definition);
        }
        active.remove(&usage);
        Ok(())
    }

    fn convert(
        mut self,
        sources: &HashSet<String>,
    ) -> Result<HashMap<String, LogicComponent>, ToolError> {
        for usage in self
            .model
            .session
            .resolved_ref()
            .elements_of_metaclass("PartUsage")
        {
            if !self.model.in_sources(usage, sources) {
                continue;
            }
            if self
                .model
                .session
                .resolved()
                .owner(usage)
                .is_some_and(|owner| !matches!(self.model.kind(owner), "Package" | "Namespace"))
            {
                continue;
            }
            let parent = self.add_packages(usage)?;
            self.expand(usage, parent, &mut HashSet::new())?;
        }
        for (port, owner) in std::mem::take(&mut self.pending_ports) {
            self.interface_binding(port, &owner)?;
        }
        for (connection, owner) in std::mem::take(&mut self.pending_connections) {
            self.connection(connection, Some(&owner))?;
        }
        for connection in self
            .model
            .session
            .resolved_ref()
            .elements_of_metaclass("ConnectionUsage")
        {
            if !self.model.in_sources(connection, sources) {
                continue;
            }
            if self
                .model
                .session
                .resolved()
                .owner(connection)
                .is_some_and(|owner| !matches!(self.model.kind(owner), "Package" | "Namespace"))
            {
                continue;
            }
            let parent = self.add_packages(connection)?;
            self.connection(connection, parent.as_deref())?;
        }
        Ok(self.components)
    }
}

fn path(parent: Option<&str>, name: &str) -> String {
    match parent {
        Some(parent) => format!("{parent}.{name}"),
        None => name.to_owned(),
    }
}

pub(crate) fn convert(
    model: &mut Model,
    sources: &HashSet<String>,
) -> Result<HashMap<String, LogicComponent>, ToolError> {
    Converter::new(model)?.convert(sources)
}
