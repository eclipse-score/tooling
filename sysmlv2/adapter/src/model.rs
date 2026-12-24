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

use diagnostics::ToolError;
use serde::Deserialize;

use crate::invalid;

#[derive(Deserialize)]
pub(crate) struct Reference {
    #[serde(rename = "@id")]
    pub(crate) id: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum PortDefinitionReferences {
    Usage(Vec<Reference>),
    Typing(Reference),
}

impl PortDefinitionReferences {
    pub(crate) fn as_slice(&self) -> &[Reference] {
        match self {
            Self::Usage(references) => references,
            Self::Typing(reference) => std::slice::from_ref(reference),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Element {
    #[serde(rename = "@id")]
    pub(crate) id: String,
    #[serde(rename = "@type")]
    pub(crate) kind: String,
    pub(crate) declared_name: Option<String>,
    pub(crate) owned_relationship: Vec<Reference>,
    #[serde(default)]
    pub(crate) owned_related_element: Vec<Reference>,
    pub(crate) superclassifier: Option<Reference>,
    pub(crate) definition: Option<Vec<Reference>>,
    pub(crate) port_definition: Option<PortDefinitionReferences>,
    pub(crate) original_port_definition: Option<Reference>,
    pub(crate) owner: Option<Reference>,
    pub(crate) is_composite: Option<bool>,
}

pub(crate) struct Model<'a> {
    pub(crate) elements: HashMap<&'a str, &'a Element>,
}

impl<'a> Model<'a> {
    pub(crate) fn new(model: &'a [Element], library: &'a [Element]) -> Result<Self, ToolError> {
        let mut elements = HashMap::new();
        for element in model.iter().chain(library) {
            if element.id.is_empty() || elements.insert(element.id.as_str(), element).is_some() {
                return Err(invalid(format!(
                    "Empty or duplicate element ID {:?}",
                    element.id
                )));
            }
        }
        Ok(Self { elements })
    }

    pub(crate) fn get(&self, id: &str) -> Result<&'a Element, ToolError> {
        self.elements
            .get(id)
            .copied()
            .ok_or_else(|| invalid(format!("Unresolved element reference {id:?}")))
    }

    pub(crate) fn package_owners(&self, element: &Element) -> Result<Vec<&'a Element>, ToolError> {
        let mut packages = Vec::new();
        let mut owner = element.owner.as_ref();
        let mut seen = HashSet::new();
        while let Some(reference) = owner {
            let element = self.get(&reference.id)?;
            if !seen.insert(element.id.as_str()) {
                return Err(invalid(format!(
                    "Cyclic package ownership at {:?}",
                    element.id
                )));
            }
            if element.kind == "Namespace"
                && element.owner.is_none()
                && element.declared_name.is_none()
            {
                break;
            }
            if !matches!(element.kind.as_str(), "Package" | "Namespace") {
                return Err(invalid(format!(
                    "Unsupported package owner {:?}: {}",
                    element.id, element.kind
                )));
            }
            usage_name(element)?;
            packages.push(element);
            owner = element.owner.as_ref();
        }
        packages.reverse();
        Ok(packages)
    }

    pub(crate) fn package_path(&self, element: &Element) -> Result<Option<String>, ToolError> {
        let names = self
            .package_owners(element)?
            .into_iter()
            .map(usage_name)
            .collect::<Result<Vec<_>, _>>()?;
        Ok((!names.is_empty()).then(|| names.join(".")))
    }

    pub(crate) fn member(&self, membership: &Element) -> Result<&'a Element, ToolError> {
        let [reference] = membership.owned_related_element.as_slice() else {
            return Err(invalid(format!(
                "Membership {:?} must own exactly one element",
                membership.id
            )));
        };
        self.get(&reference.id)
    }

    pub(crate) fn definition(&self, usage: &Element) -> Result<&'a Element, ToolError> {
        let references = usage.definition.as_deref().ok_or_else(|| {
            invalid(format!(
                "Part {:?} is missing full-JSON definition information",
                usage.id
            ))
        })?;
        let [reference] = references else {
            return Err(invalid(format!(
                "Part {:?} must have exactly one definition",
                usage.id
            )));
        };
        let definition = self.get(&reference.id)?;
        if definition.kind != "PartDefinition" {
            return Err(invalid(format!(
                "Part {:?} is not typed by a PartDefinition",
                usage.id
            )));
        }
        Ok(definition)
    }

    pub(crate) fn ancestry(&self, definition: &'a Element) -> Result<Vec<&'a Element>, ToolError> {
        let mut ancestors = Vec::new();
        self.collect_ancestry(
            definition,
            &mut HashSet::new(),
            &mut HashSet::new(),
            &mut ancestors,
        )?;
        Ok(ancestors)
    }

    fn collect_ancestry(
        &self,
        definition: &'a Element,
        active: &mut HashSet<&'a str>,
        seen: &mut HashSet<&'a str>,
        ancestors: &mut Vec<&'a Element>,
    ) -> Result<(), ToolError> {
        if !active.insert(&definition.id) {
            return Err(invalid(format!(
                "Cyclic type specialization at {:?}",
                definition.id
            )));
        }
        if seen.insert(definition.id.as_str()) {
            ancestors.push(definition);
            for reference in &definition.owned_relationship {
                let relationship = self.get(&reference.id)?;
                if relationship.kind == "Subclassification" {
                    let parent = relationship.superclassifier.as_ref().ok_or_else(|| {
                        invalid(format!(
                            "Subclassification {:?} has no superclassifier",
                            relationship.id
                        ))
                    })?;
                    let parent = self.get(&parent.id)?;
                    if parent.kind != definition.kind {
                        return Err(invalid(format!(
                            "Unsupported superclass {:?}: {}",
                            parent.id, parent.kind
                        )));
                    }
                    self.collect_ancestry(parent, active, seen, ancestors)?;
                }
            }
        }
        active.remove(definition.id.as_str());
        Ok(())
    }
}

pub(crate) fn usage_name(usage: &Element) -> Result<&str, ToolError> {
    let name = usage.declared_name.as_deref().ok_or_else(|| {
        invalid(format!(
            "Anonymous architecture part {:?} is not supported",
            usage.id
        ))
    })?;
    let mut characters = name.chars();
    if !characters
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        || !characters.all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(invalid(format!(
            "Architecture part name {name:?} must be an identifier"
        )));
    }
    Ok(name)
}
