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

//! Maps named SCORE part usages from toolkit full JSON to the component metamodel.

use std::collections::{HashMap, HashSet};

use crate::model::{usage_name, Element, Model, PortDefinitionReferences};
use crate::{invalid, Architecture};
use component_diagram::{
    ComponentRelationType, ComponentType, EndpointRole, LogicComponent, LogicRelation,
    SourceLocation,
};
use diagnostics::ToolError;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Design,
    Seooc,
    Component,
    Unit,
    PublicApi,
    InternalApi,
}

const MARKERS: [(&str, Kind); 6] = [
    ("ArchitectureDesignSCORE", Kind::Design),
    ("SEooCSCORE", Kind::Seooc),
    ("ComponentSCORE", Kind::Component),
    ("UnitSCORE", Kind::Unit),
    ("PublicApiPortSCORE", Kind::PublicApi),
    ("InternalApiPortSCORE", Kind::InternalApi),
];

struct Converter<'a> {
    model: Model<'a>,
    markers: HashMap<&'a str, Kind>,
}

impl<'a> Converter<'a> {
    fn new(model: &'a [Element], library: &'a [Element]) -> Result<Self, ToolError> {
        let mut indexed = Self {
            model: Model::new(model, library)?,
            markers: HashMap::new(),
        };
        let packages: Vec<_> = library
            .iter()
            .filter(|element| {
                element.kind == "Package"
                    && element.declared_name.as_deref() == Some("SCOREArchitectureDefinitions")
            })
            .collect();
        let [package] = packages.as_slice() else {
            return Err(invalid(
                "Library must contain exactly one SCOREArchitectureDefinitions package",
            ));
        };
        for reference in &package.owned_relationship {
            let membership = indexed.model.get(&reference.id)?;
            if membership.kind != "OwningMembership" {
                continue;
            }
            let member = indexed.model.member(membership)?;
            for (name, kind) in MARKERS {
                if member.declared_name.as_deref() == Some(name) {
                    let metaclass = match kind {
                        Kind::PublicApi | Kind::InternalApi => "PortDefinition",
                        _ => "PartDefinition",
                    };
                    if member.kind != metaclass
                        || indexed.markers.values().any(|value| *value == kind)
                    {
                        return Err(invalid(format!("Invalid or duplicate SCORE marker {name}")));
                    }
                    indexed.markers.insert(&member.id, kind);
                }
            }
        }
        if indexed.markers.len() != MARKERS.len() {
            return Err(invalid(
                "Library is missing SCORE architecture marker definitions",
            ));
        }
        Ok(indexed)
    }

    fn add_packages(
        &self,
        element: &Element,
        components: &mut HashMap<String, LogicComponent>,
        source: &str,
    ) -> Result<Option<String>, ToolError> {
        let mut parent: Option<String> = None;
        for package in self.model.package_owners(element)? {
            let name = usage_name(package)?;
            let id = match &parent {
                Some(parent) => format!("{parent}.{name}"),
                None => name.to_string(),
            };
            let node = LogicComponent {
                id: id.clone(),
                name: Some(name.to_string()),
                alias: None,
                parent_id: parent,
                element_type: ComponentType::Package,
                stereotype: None,
                relations: Vec::new(),
                source_location: SourceLocation::new(source.to_string(), 0),
            };
            if let Some(existing) = components.get(&id) {
                if existing != &node {
                    return Err(invalid(format!("Duplicate architecture path {id:?}")));
                }
            } else {
                components.insert(id.clone(), node);
            }
            parent = Some(id);
        }
        Ok(parent)
    }

    fn classify(&self, usage: &Element) -> Result<Option<Kind>, ToolError> {
        let mut kinds = Vec::new();
        for ancestor in self.model.ancestry(self.model.definition(usage)?)? {
            if let Some(kind) = self.markers.get(ancestor.id.as_str()) {
                if !kinds.contains(kind) {
                    kinds.push(*kind);
                }
            }
        }
        match kinds.as_slice() {
            [] => Ok(None),
            [kind] => Ok(Some(*kind)),
            _ => Err(invalid(format!(
                "Part {:?} has conflicting SCORE classifications",
                usage.id
            ))),
        }
    }

    fn children(&self, usage: &'a Element) -> Result<Vec<&'a Element>, ToolError> {
        let ancestors = self.model.ancestry(self.model.definition(usage)?)?;
        let mut children = Vec::new();
        let mut seen = HashSet::new();
        for owner in std::iter::once(usage).chain(ancestors) {
            for reference in &owner.owned_relationship {
                let relationship = self.model.get(&reference.id)?;
                match relationship.kind.as_str() {
                    "FeatureMembership" => {
                        let child = self.model.member(relationship)?;
                        if !matches!(child.kind.as_str(), "PartUsage" | "PortUsage") {
                            return Err(invalid(format!(
                                "Adapter does not support {} {:?} in {:?}",
                                child.kind, child.id, owner.id
                            )));
                        }
                        if seen.insert(child.id.as_str()) {
                            children.push(child);
                        }
                    }
                    "Redefinition" => {
                        return Err(invalid(format!(
                            "Part redefinition is not supported at {:?}",
                            owner.id
                        )));
                    }
                    _ => {}
                }
            }
        }
        Ok(children)
    }

    fn public_interface(
        &self,
        port: &Element,
        owner: &str,
        components: &mut HashMap<String, LogicComponent>,
        source: &str,
    ) -> Result<(), ToolError> {
        usage_name(port)?;
        let references = port
            .port_definition
            .as_ref()
            .map(PortDefinitionReferences::as_slice)
            .ok_or_else(|| {
                invalid(format!(
                    "Port {:?} is missing full-JSON portDefinition",
                    port.id
                ))
            })?;
        let [reference] = references else {
            return Err(invalid(format!(
                "Port {:?} must have exactly one port definition",
                port.id
            )));
        };
        let typed_definition = self.model.get(&reference.id)?;
        // SCORE roles follow port-definition typing.
        let (definition, source_role) = match typed_definition.kind.as_str() {
            "PortDefinition" => (typed_definition, EndpointRole::Provided),
            "ConjugatedPortDefinition" => {
                let original = typed_definition
                    .original_port_definition
                    .as_ref()
                    .ok_or_else(|| {
                        invalid(format!(
                            "Conjugated port definition {:?} is missing originalPortDefinition",
                            typed_definition.id
                        ))
                    })?;
                let original = self.model.get(&original.id)?;
                if original.kind != "PortDefinition" {
                    return Err(invalid(format!(
                        "Conjugated port definition {:?} must reference an ordinary PortDefinition",
                        typed_definition.id
                    )));
                }
                (original, EndpointRole::Required)
            }
            _ => {
                return Err(invalid(format!(
                    "Port {:?} has unsupported typing {}",
                    port.id, typed_definition.kind
                )))
            }
        };
        let ancestors = self.model.ancestry(definition)?;
        let kinds: HashSet<_> = ancestors
            .iter()
            .filter_map(|ancestor| self.markers.get(ancestor.id.as_str()).copied())
            .collect();
        if kinds.len() != 1 || !kinds.contains(&Kind::PublicApi) {
            return Err(invalid(format!(
                "Port {:?} must specialize only PublicApiPortSCORE",
                port.id
            )));
        }
        if components[owner].stereotype.as_deref() != Some("SEooC") {
            return Err(invalid(format!(
                "Public port {:?} must belong to a SEooC",
                port.id
            )));
        }
        for element in std::iter::once(port).chain(ancestors) {
            for reference in &element.owned_relationship {
                let relationship = self.model.get(&reference.id)?;
                if matches!(
                    relationship.kind.as_str(),
                    "FeatureMembership" | "Redefinition"
                ) {
                    return Err(invalid(format!(
                        "Public interface features or redefinitions are not supported at {:?}",
                        element.id
                    )));
                }
            }
        }
        let name = usage_name(definition)?;
        let scope = self.model.package_path(definition)?;
        for other in self.model.elements.values().filter(|other| {
            other.kind == "PortDefinition"
                && other.id != definition.id
                && other.declared_name.as_deref() == Some(name)
        }) {
            if self.model.package_path(other)? == scope {
                return Err(invalid(format!(
                    "Ambiguous public interface name {name:?} in package {scope:?}"
                )));
            }
        }
        let parent_id = self.add_packages(definition, components, source)?;
        let interface_id = match &parent_id {
            Some(parent) => format!("{parent}.{name}"),
            None => name.to_string(),
        };
        let interface = LogicComponent {
            id: interface_id.clone(),
            name: Some(name.to_string()),
            alias: None,
            parent_id,
            element_type: ComponentType::Interface,
            stereotype: None,
            relations: Vec::new(),
            source_location: SourceLocation::new(source.to_string(), 0),
        };
        if let Some(existing) = components.get(&interface_id) {
            if existing != &interface {
                return Err(invalid(format!(
                    "Duplicate architecture path {interface_id:?}"
                )));
            }
        } else {
            components.insert(interface_id.clone(), interface);
        }
        let relation = LogicRelation {
            target: interface_id,
            annotation: None,
            relation_type: ComponentRelationType::InterfaceBinding,
            source_role,
            source_location: SourceLocation::new(source.to_string(), 0),
        };
        let owner = components
            .get_mut(owner)
            .expect("Expanded port owner exists");
        if !owner.relations.contains(&relation) {
            owner.relations.push(relation);
        }
        Ok(())
    }

    fn expand(
        &self,
        usage: &'a Element,
        parent: Option<&str>,
        active: &mut HashSet<&'a str>,
        source: &str,
        components: &mut HashMap<String, LogicComponent>,
    ) -> Result<(), ToolError> {
        let is_entry = active.is_empty();
        let definition = self.model.definition(usage)?;
        if !active.insert(&definition.id) {
            return Err(invalid(format!(
                "Recursive part composition at {:?}",
                usage.id
            )));
        }
        let name = usage_name(usage)?;
        let kind = self.classify(usage)?.ok_or_else(|| {
            invalid(format!(
                "Part {:?} does not specialize a SCORE architecture type",
                usage.id
            ))
        })?;
        if !is_entry && usage.is_composite != Some(true) {
            return Err(invalid(format!("Part {:?} must be composite", usage.id)));
        }
        let id = match parent {
            Some(parent) => format!("{parent}.{name}"),
            None => name.to_string(),
        };
        let next_parent = if kind == Kind::Design {
            if !is_entry {
                return Err(invalid(
                    "Nested architecture design roots are not supported",
                ));
            }
            parent
        } else {
            let (element_type, stereotype) = match kind {
                Kind::Seooc => (ComponentType::Package, "SEooC"),
                Kind::Component => (ComponentType::Component, "component"),
                Kind::Unit => (ComponentType::Component, "unit"),
                Kind::Design => unreachable!(),
                Kind::PublicApi | Kind::InternalApi => unreachable!(),
            };
            let component = LogicComponent {
                id: id.clone(),
                name: Some(name.to_string()),
                alias: None,
                parent_id: parent.map(str::to_string),
                element_type,
                stereotype: Some(stereotype.to_string()),
                relations: Vec::new(),
                source_location: SourceLocation::new(source.to_string(), 0),
            };
            if components.insert(id.clone(), component).is_some() {
                return Err(invalid(format!("Duplicate architecture path {id:?}")));
            }
            Some(id.as_str())
        };
        for child in self.children(usage)? {
            if child.kind == "PortUsage" {
                let owner = next_parent.ok_or_else(|| {
                    invalid("Architecture design containers cannot own public ports")
                })?;
                self.public_interface(child, owner, components, source)?;
            } else {
                self.expand(child, next_parent, active, source, components)?;
            }
        }
        active.remove(definition.id.as_str());
        Ok(())
    }
}

pub fn adapt(
    model_json: &str,
    library_json: &str,
    source: &str,
) -> Result<Architecture, ToolError> {
    let model: Vec<Element> = serde_json::from_str(model_json)
        .map_err(|error| invalid(format!("Invalid model JSON: {error}")))?;
    let library: Vec<Element> = serde_json::from_str(library_json)
        .map_err(|error| invalid(format!("Invalid library JSON: {error}")))?;
    let indexed = Converter::new(&model, &library)?;
    let mut roots = Vec::new();
    let mut seooc_roots = Vec::new();
    for element in &model {
        if element.kind != "PartUsage" {
            continue;
        }
        let kind = indexed.classify(element)?;
        if kind == Some(Kind::Design) {
            roots.push(element);
        } else if kind == Some(Kind::Seooc) {
            let top_level = match &element.owner {
                Some(owner) => matches!(
                    indexed.model.get(&owner.id)?.kind.as_str(),
                    "Package" | "Namespace"
                ),
                None => true,
            };
            if top_level {
                seooc_roots.push(element);
            }
        }
    }
    let has_design_root = !roots.is_empty();
    if roots.is_empty() {
        roots = seooc_roots;
    } else if !seooc_roots.is_empty() {
        return Err(invalid(
            "Architecture design roots cannot be mixed with top-level SEooC roots",
        ));
    }
    let [root] = roots.as_slice() else {
        return Err(invalid(format!(
            "Expected exactly one architecture design or top-level SEooC part usage, found {}",
            roots.len()
        )));
    };
    let mut components = HashMap::new();
    let parent = indexed.add_packages(root, &mut components, source)?;
    let package_count = components.len();
    indexed.expand(
        root,
        parent.as_deref(),
        &mut HashSet::new(),
        source,
        &mut components,
    )?;
    if components.len() == package_count {
        return Err(invalid(
            "Architecture design contains no architecture parts",
        ));
    }
    Ok(Architecture {
        name: if has_design_root {
            Some(usage_name(root)?.to_string())
        } else {
            None
        },
        components,
    })
}
