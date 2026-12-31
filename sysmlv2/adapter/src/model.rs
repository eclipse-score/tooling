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

use std::collections::HashSet;

use diagnostics::{Finding, ToolError};
use sysmlv2_model::json::{Derived, ElementRef};
use sysmlv2_transform::{Library, Session, Severity};

use crate::invalid;

pub(crate) struct Model {
    pub(crate) session: Session,
    pub(crate) warnings: Vec<Finding>,
}

impl Model {
    pub(crate) fn new(sources: Vec<(String, String)>, library: Library) -> Result<Self, ToolError> {
        if sources.is_empty() {
            return Err(invalid("Expected at least one SysML source"));
        }
        let mut filenames = HashSet::new();
        for (filename, _) in &sources {
            if !filenames.insert(filename) {
                return Err(invalid(format!(
                    "Duplicate SysML source filename {filename:?}"
                )));
            }
        }
        let session = Session::from_sources_with_library(sources, Some(library))
            .map_err(|error| invalid(format!("Failed to parse SysML: {error}")))?;
        if !session.warnings().is_empty() {
            return Err(invalid(format!(
                "SDK session warnings: {:?}",
                session.warnings()
            )));
        }
        let mut warnings = Vec::new();
        for reference in session.resolved_ref().unresolved_references() {
            let filename = &session.model().unit(reference.unit).name;
            let line = session
                .resolved_ref()
                .span_lines(reference.unit, reference.span)
                .ok_or_else(|| invalid("SDK reference has no line index"))?
                .0;
            let location = diagnostics::SourceLocation::new(filename.clone(), line);
            let message = format!(
                "Unresolved reference {:?} in {filename}:{line}",
                reference.spelling
            );
            if session.resolved_ref().is_library_element(reference.owner) {
                warnings
                    .push(Finding::new("sysml-adapter.library-reference", message).at(&location));
            } else {
                return Err(invalid(message));
            }
        }
        Ok(Self { session, warnings })
    }

    pub(crate) fn validate(&mut self) -> Result<(), ToolError> {
        for finding in self.session.check_findings() {
            let location = diagnostics::SourceLocation::new(finding.unit.clone(), finding.line);
            let message = format!(
                "Invalid SysML at {}:{}: {}",
                finding.unit, finding.line, finding.message
            );
            if finding.severity == Severity::Error {
                return Err(invalid(message));
            }
            self.warnings
                .push(Finding::new("sysml-adapter.sdk-warning", finding.message).at(&location));
        }
        Ok(())
    }

    pub(crate) fn kind(&self, e: ElementRef) -> &'static str {
        self.session.resolved_ref().element_type(e)
    }

    pub(crate) fn name(&self, e: ElementRef) -> Result<String, ToolError> {
        let name = self
            .session
            .resolved_ref()
            .element_name(e)
            .ok_or_else(|| invalid("Anonymous architecture element is not supported"))?;
        Ok(name.to_owned())
    }

    pub(crate) fn source(&self, e: ElementRef) -> Result<diagnostics::SourceLocation, ToolError> {
        let resolved = self.session.resolved_ref();
        let unit = resolved.unit_of(e);
        let file = self.session.model().unit(unit).name.clone();
        let line = match resolved.declaration_site(e) {
            Some((unit, span)) => {
                resolved
                    .span_lines(unit, span)
                    .ok_or_else(|| invalid("SDK declaration has no line index"))?
                    .0
            }
            None => 0,
        };
        Ok(diagnostics::SourceLocation::new(file, line))
    }

    pub(crate) fn in_sources(&self, e: ElementRef, sources: &HashSet<String>) -> bool {
        let resolved = self.session.resolved_ref();
        !resolved.is_library_element(e)
            && sources.contains(&self.session.model().unit(resolved.unit_of(e)).name)
    }

    pub(crate) fn definition(
        &mut self,
        usage: ElementRef,
    ) -> Result<Option<ElementRef>, ToolError> {
        let types = self.session.resolved().typings(usage);
        if types.is_empty() {
            return Ok(None);
        }
        let [definition] = types.as_slice() else {
            return Err(invalid(format!(
                "Part {:?} must have at most one definition",
                self.name(usage)?
            )));
        };
        if self.kind(*definition) != "PartDefinition" {
            return Err(invalid("Part is not typed by a PartDefinition"));
        }
        Ok(Some(*definition))
    }

    pub(crate) fn reference(
        &mut self,
        e: ElementRef,
        property: &str,
    ) -> Result<ElementRef, ToolError> {
        let Derived::Value(value) = self.session.resolved().derived(e, property) else {
            return Err(invalid(format!("SDK does not compute {property}")));
        };
        value
            .element()
            .ok_or_else(|| invalid(format!("Missing or unresolved {property}")))
    }

    pub(crate) fn complete_inheritance(&mut self, e: ElementRef) -> Result<(), ToolError> {
        if self.session.resolved().inheritance_incomplete(e, false) {
            return Err(invalid(
                "Cyclic type specialization or incomplete inherited members",
            ));
        }
        Ok(())
    }

    pub(crate) fn declaration_owners(&mut self, e: ElementRef) -> Vec<ElementRef> {
        let kind = self.kind(e);
        let mut owners = vec![e];
        for definition in self.session.resolved_ref().elements_of_metaclass(kind) {
            if definition != e && self.session.resolved().conforms(e, definition) {
                owners.push(definition);
            }
        }
        owners
    }

    pub(crate) fn children(
        &mut self,
        usage: ElementRef,
        definition: Option<ElementRef>,
    ) -> Result<Vec<ElementRef>, ToolError> {
        self.complete_inheritance(usage)?;
        let mut declared = HashSet::new();
        let mut owners = vec![usage];
        if let Some(definition) = definition {
            self.complete_inheritance(definition)?;
            owners.extend(self.declaration_owners(definition));
        }
        for owner in owners {
            for relationship in self.session.resolved_ref().owned_relationships(owner) {
                match self.kind(relationship) {
                    "FeatureMembership" => {
                        let children = self
                            .session
                            .resolved_ref()
                            .owned_related_elements(relationship);
                        let [child] = children.as_slice() else {
                            return Err(invalid("Membership must own exactly one element"));
                        };
                        if !matches!(
                            self.kind(*child),
                            "PartUsage" | "PortUsage" | "ConnectionUsage"
                        ) {
                            return Err(invalid(format!(
                                "Adapter does not support {}",
                                self.kind(*child)
                            )));
                        }
                        self.reject_redefinition(*child)?;
                        declared.insert(*child);
                    }
                    "Redefinition" => return Err(invalid("Part redefinition is not supported")),
                    _ => {}
                }
            }
        }
        let children = self.session.resolved().effective_features(usage, false);
        if children.iter().any(|child| !declared.contains(child)) {
            return Err(invalid(
                "Imported or non-owning architecture features are not supported",
            ));
        }
        Ok(children)
    }

    pub(crate) fn reject_redefinition(&self, e: ElementRef) -> Result<(), ToolError> {
        if self
            .session
            .resolved_ref()
            .owned_relationships(e)
            .iter()
            .any(|r| self.kind(*r) == "Redefinition")
        {
            return Err(invalid("Part or port redefinition is not supported"));
        }
        Ok(())
    }

    pub(crate) fn package_owners(&mut self, e: ElementRef) -> Result<Vec<ElementRef>, ToolError> {
        let mut packages = Vec::new();
        let mut owner = self.session.resolved().owner(e);
        let mut seen = HashSet::new();
        while let Some(package) = owner {
            if !seen.insert(package) {
                return Err(invalid("Cyclic package ownership"));
            }
            let parent = self.session.resolved().owner(package);
            if self.kind(package) == "Namespace"
                && parent.is_none()
                && self.session.resolved_ref().element_name(package).is_none()
            {
                break;
            }
            if !matches!(self.kind(package), "Package" | "Namespace" | "PartUsage") {
                return Err(invalid(format!(
                    "Unsupported package owner: {}",
                    self.kind(package)
                )));
            }
            self.name(package)?;
            packages.push(package);
            owner = parent;
        }
        packages.reverse();
        Ok(packages)
    }
}
