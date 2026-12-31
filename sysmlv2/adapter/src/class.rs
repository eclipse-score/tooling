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

use class_diagram::{
    ClassDiagram, EntityType, FunctionArgument, Method, MethodModifier, ParameterDirection,
    SimpleEntity, TypeDescription, Visibility,
};
use diagnostics::ToolError;
use sysmlv2_model::{
    check::metaclass_conforms,
    json::{Derived, DerivedValue, ElementRef},
};

use crate::{invalid, model::Model};

pub(crate) fn convert(
    model: &mut Model,
    sources: &HashSet<String>,
) -> Result<ClassDiagram, ToolError> {
    let mut diagram = ClassDiagram::default();
    if sources.is_empty() {
        return Ok(diagram);
    }
    let marker = model
        .session
        .resolved()
        .resolve_qualified("SCOREArchitectureDefinitions::InternalApiPortSCORE")
        .ok_or_else(|| invalid("Library must contain InternalApiPortSCORE"))?;
    let mut definitions = HashSet::new();
    let mut pending = Vec::new();
    for kind in ["PortDefinition", "PartUsage", "PartDefinition", "PortUsage"] {
        for element in model.session.resolved_ref().elements_of_metaclass(kind) {
            if model.in_sources(element, sources) {
                pending.push(element);
            }
        }
    }
    let mut visited = HashSet::new();
    while let Some(element) = pending.pop() {
        if !visited.insert(element) {
            continue;
        }
        match model.kind(element) {
            "PortDefinition" => {
                if model.session.resolved().conforms(element, marker) {
                    definitions.insert(element);
                }
            }
            "PortUsage" => {
                for typed in model.session.resolved().typings(element) {
                    pending.push(if model.kind(typed) == "ConjugatedPortDefinition" {
                        model.reference(typed, "originalPortDefinition")?
                    } else {
                        typed
                    });
                }
            }
            "PartUsage" | "PartDefinition" => {
                pending.extend(model.session.resolved().effective_features(element, false));
            }
            _ => {}
        }
    }
    for definition in definitions {
        if let Some(entity) = interface(model, definition)? {
            if diagram
                .entities
                .iter()
                .any(|previous| previous.id == entity.id)
            {
                return Err(invalid(format!(
                    "Duplicate internal API path {:?}",
                    entity.id
                )));
            }
            diagram.entities.push(entity);
        }
    }
    diagram
        .entities
        .sort_by(|left, right| left.id.cmp(&right.id));
    Ok(diagram)
}

fn interface(model: &mut Model, definition: ElementRef) -> Result<Option<SimpleEntity>, ToolError> {
    let methods = interface_methods(model, definition)?;
    if methods.is_empty() {
        return Ok(None);
    }
    let namespaces = model.package_owners(definition)?;
    let parent = namespaces
        .into_iter()
        .map(|owner| model.name(owner))
        .collect::<Result<Vec<_>, _>>()?
        .join(".");
    let name = model.name(definition)?;
    let enclosing_namespace_id = (!parent.is_empty()).then_some(parent);
    let id = match &enclosing_namespace_id {
        Some(parent) => format!("{parent}.{name}"),
        None => name.clone(),
    };
    Ok(Some(SimpleEntity {
        id,
        name,
        enclosing_namespace_id,
        entity_type: EntityType::Interface,
        methods,
        source_location: model.source(definition)?,
        ..SimpleEntity::default()
    }))
}

fn effective_types(model: &mut Model, feature: ElementRef) -> Result<Vec<ElementRef>, ToolError> {
    match model.session.resolved().derived(feature, "type") {
        Derived::Value(DerivedValue::Elements(types)) => Ok(types),
        Derived::Value(DerivedValue::References(types)) => types
            .into_iter()
            .map(|reference| {
                reference
                    .element()
                    .ok_or_else(|| invalid("API feature type is outside the resolved model"))
            })
            .collect(),
        value => Err(invalid(format!(
            "SDK could not determine API feature types: {value:?}"
        ))),
    }
}

fn typed_value(
    model: &mut Model,
    feature: ElementRef,
) -> Result<Option<TypeDescription>, ToolError> {
    let types = effective_types(model, feature)?;
    if types.is_empty() {
        return Ok(None);
    }
    let names = types
        .into_iter()
        .map(|definition| {
            model
                .session
                .resolved()
                .element_qualified_name(definition)
                .ok_or_else(|| invalid("API parameter type has no qualified name"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(TypeDescription::from(names.join(", "))))
}

fn multiplicity(model: &mut Model, feature: ElementRef) -> Result<Option<String>, ToolError> {
    if model
        .session
        .resolved()
        .declared_multiplicity(feature)
        .is_none()
    {
        for relationship in model.session.resolved_ref().owned_relationships(feature) {
            if model
                .session
                .resolved_ref()
                .owned_related_elements(relationship)
                .iter()
                .any(|member| model.kind(*member) == "MultiplicityRange")
            {
                return Err(invalid("SDK could not evaluate API parameter multiplicity"));
            }
        }
        return Ok(None);
    }
    let (lower, upper) = model
        .session
        .resolved()
        .effective_cardinality(feature)
        .ok_or_else(|| {
            invalid("SDK could not determine API parameter multiplicity as integer bounds")
        })?;
    Ok(Some(match upper {
        Some(upper) if lower == upper => lower.to_string(),
        Some(upper) => format!("{lower}..{upper}"),
        None => format!("{lower}..*"),
    }))
}

fn interface_methods(model: &mut Model, definition: ElementRef) -> Result<Vec<Method>, ToolError> {
    model.complete_inheritance(definition)?;
    let features = model
        .session
        .resolved()
        .effective_features(definition, false);
    let mut methods = Vec::new();
    for action in features {
        if !metaclass_conforms(model.kind(action), "ActionUsage") {
            continue;
        }
        methods.push(action_method(model, action)?);
    }
    Ok(methods)
}

fn action_method(model: &mut Model, action: ElementRef) -> Result<Method, ToolError> {
    model.complete_inheritance(action)?;
    let types = effective_types(model, action)?;
    let mut method = Method {
        name: feature_name(model, action)?,
        visibility: match model.session.resolved_ref().member_visibility(action) {
            None | Some("public") => Visibility::Public,
            Some("private") => Visibility::Private,
            Some("protected") => Visibility::Protected,
            Some(visibility) => {
                return Err(invalid(format!(
                    "Unsupported API operation visibility: {visibility:?}"
                )))
            }
        },
        source_location: model.source(action)?,
        ..Method::default()
    };
    if model.session.resolved_ref().is_abstract(action)
        || types
            .iter()
            .any(|definition| model.session.resolved_ref().is_abstract(*definition))
    {
        method.modifiers.push(MethodModifier::Abstract);
    }
    let mut has_return_parameter = false;
    for parameter in model.session.resolved().effective_features(action, false) {
        if !model.session.resolved_ref().is_parameter(parameter) {
            continue;
        }

        let value_type = typed_value(model, parameter)?;
        let multiplicity = multiplicity(model, parameter)?;
        if model
            .session
            .resolved_ref()
            .owning_membership_type(parameter)
            == Some("ReturnParameterMembership")
        {
            if has_return_parameter {
                return Err(invalid("API action has multiple results"));
            }
            has_return_parameter = true;
            method.return_type = value_type;
            method.return_multiplicity = multiplicity;
        } else {
            method.parameters.push(FunctionArgument {
                name: feature_name(model, parameter)?,
                param_type: value_type,
                direction: parameter_direction(model, parameter)?,
                multiplicity,
                ..FunctionArgument::default()
            });
        }
    }
    Ok(method)
}

fn feature_name(model: &mut Model, feature: ElementRef) -> Result<String, ToolError> {
    model
        .session
        .resolved()
        .element_effective_name(feature)
        .ok_or_else(|| invalid("API feature has no effective name"))
}

fn parameter_direction(
    model: &mut Model,
    parameter: ElementRef,
) -> Result<Option<ParameterDirection>, ToolError> {
    let direction = model
        .session
        .resolved()
        .property(parameter, "direction")
        .map_err(|error| {
            invalid(format!(
                "SDK could not determine API parameter direction: {error}"
            ))
        })?;
    match direction.as_str() {
        Some("in") => Ok(Some(ParameterDirection::In)),
        Some("out") => Ok(Some(ParameterDirection::Out)),
        Some("inout") => Ok(Some(ParameterDirection::InOut)),
        None if direction.is_null() => Ok(None),
        _ => Err(invalid(format!(
            "Unsupported API parameter direction: {direction}"
        ))),
    }
}
