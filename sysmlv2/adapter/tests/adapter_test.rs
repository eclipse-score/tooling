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

use component_diagram::{ComponentRelationType, ComponentType, EndpointRole};
use diagnostics::ToolError;
use hierarchy_adapter::{adapt, Architecture};
use serde_json::{json, Value};

fn element(id: &str, kind: &str, name: Option<&str>) -> Value {
    json!({"@id": id, "@type": kind, "declaredName": name, "ownedRelationship": []})
}

fn definition(elements: &mut Vec<Value>, id: &str, parent: &str, children: &[&str]) {
    let mut value = element(id, "PartDefinition", Some(id));
    let relationship = format!("{id}-specialization");
    value["ownedRelationship"] = json!([{"@id": relationship}]);
    elements.push(json!({
        "@id": relationship, "@type": "Subclassification", "ownedRelationship": [],
        "superclassifier": {"@id": parent}
    }));
    for child in children {
        elements.iter_mut().find(|e| e["@id"] == *child).unwrap()["owner"] = json!({"@id": id});
        let membership = format!("{id}-{child}-membership");
        value["ownedRelationship"]
            .as_array_mut()
            .unwrap()
            .push(json!({"@id": membership}));
        elements.push(json!({
            "@id": membership, "@type": "FeatureMembership", "ownedRelationship": [],
            "ownedRelatedElement": [{"@id": child}]
        }));
    }
    elements.push(value);
}

fn part(id: &str, name: &str, definition: &str) -> Value {
    let mut value = element(id, "PartUsage", Some(name));
    value["definition"] = json!([{"@id": definition}]);
    value["isComposite"] = json!(true);
    value
}

fn fixture() -> (Vec<Value>, Vec<Value>) {
    let mut library = vec![element(
        "score",
        "Package",
        Some("SCOREArchitectureDefinitions"),
    )];
    for (name, metaclass) in [
        ("ArchitectureDesignSCORE", "PartDefinition"),
        ("SEooCSCORE", "PartDefinition"),
        ("ComponentSCORE", "PartDefinition"),
        ("UnitSCORE", "PartDefinition"),
        ("PublicApiPortSCORE", "PortDefinition"),
        ("InternalApiPortSCORE", "PortDefinition"),
    ] {
        let membership = format!("{name}-membership");
        library[0]["ownedRelationship"]
            .as_array_mut()
            .unwrap()
            .push(json!({"@id": membership}));
        library.push(json!({
            "@id": membership, "@type": "OwningMembership", "ownedRelationship": [],
            "ownedRelatedElement": [{"@id": name}]
        }));
        library.push(element(name, metaclass, Some(name)));
    }
    let mut model = vec![
        part("root", "design", "Design"),
        part("seooc", "system", "System"),
        part("component", "controller", "Controller"),
        part("unit", "reader", "Reader"),
    ];
    model[0]["isComposite"] = json!(false);
    definition(&mut model, "Design", "ArchitectureDesignSCORE", &["seooc"]);
    definition(&mut model, "System", "SEooCSCORE", &["component"]);
    definition(&mut model, "Controller", "ComponentSCORE", &["unit"]);
    definition(&mut model, "Reader", "UnitSCORE", &[]);
    (model, library)
}

fn convert(model: &[Value], library: &[Value]) -> Result<Architecture, ToolError> {
    adapt(
        &json!(model).to_string(),
        &json!(library).to_string(),
        "model.json",
    )
}

fn public_fixture() -> (Vec<Value>, Vec<Value>) {
    let (mut model, library) = fixture();
    model.retain(|e| e["@id"] != "root");
    model.push(element("package", "Package", Some("Example")));
    let seooc = model.iter_mut().find(|e| e["@id"] == "seooc").unwrap();
    seooc["owner"] = json!({"@id": "package"});
    seooc["isComposite"] = json!(false);
    definition(&mut model, "Contract", "PublicApiPortSCORE", &[]);
    model.iter_mut().find(|e| e["@id"] == "Contract").unwrap()["@type"] = json!("PortDefinition");
    model.iter_mut().find(|e| e["@id"] == "Contract").unwrap()["owner"] = json!({"@id": "package"});
    add_public_port(&mut model, "System", "api", "Contract");
    (model, library)
}

fn add_public_port(model: &mut Vec<Value>, owner: &str, name: &str, contract: &str) {
    let mut port = element(name, "PortUsage", Some(name));
    port["portDefinition"] = json!([{"@id": contract}]);
    model.push(port);
    let membership = format!("{name}-membership");
    model.push(json!({
        "@id": membership, "@type": "FeatureMembership", "ownedRelationship": [],
        "ownedRelatedElement": [{"@id": name}]
    }));
    model.iter_mut().find(|e| e["@id"] == owner).unwrap()["ownedRelationship"]
        .as_array_mut()
        .unwrap()
        .push(json!({"@id": membership}));
}

#[test]
fn expands_standalone_seooc_and_inherited_public_ports() {
    let (mut model, library) = public_fixture();
    definition(&mut model, "DerivedSystem", "System", &[]);
    model.iter_mut().find(|e| e["@id"] == "seooc").unwrap()["definition"] =
        json!([{"@id": "DerivedSystem"}]);
    add_public_port(&mut model, "DerivedSystem", "otherApi", "Contract");
    let graph = convert(&model, &library).unwrap();
    assert_eq!(graph.name, None);
    assert_eq!(
        graph.components["Example.system"].name.as_deref(),
        Some("system")
    );
    assert_eq!(graph.components.len(), 5);
    let interface = &graph.components["Example.Contract"];
    assert_eq!(interface.element_type, ComponentType::Interface);
    assert_eq!(interface.parent_id.as_deref(), Some("Example"));
    let relations = &graph.components["Example.system"].relations;
    assert_eq!(relations.len(), 1);
    assert_eq!(relations[0].target, "Example.Contract");
    assert_eq!(relations[0].source_role, EndpointRole::Provided);
    assert_eq!(
        relations[0].relation_type,
        ComponentRelationType::InterfaceBinding
    );
    model.reverse();
    assert_eq!(
        graph.components,
        convert(&model, &library).unwrap().components
    );
}

#[test]
fn rejects_ambiguous_standalone_and_mixed_roots() {
    let (mut model, library) = public_fixture();
    model.push(part("another-system", "other", "System"));
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("found 2"));
    model.pop();
    model.push(part("root", "design", "Design"));
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("cannot be mixed"));
}

#[test]
fn rejects_unsupported_public_port_typing_and_placement() {
    let (mut model, library) = public_fixture();
    model.iter_mut().find(|e| e["@id"] == "api").unwrap()["portDefinition"] =
        json!([{"@id": "missing"}]);
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Unresolved"));
    model.iter_mut().find(|e| e["@id"] == "api").unwrap()["portDefinition"] =
        json!([{"@id": "Contract"}]);
    model.iter_mut().find(|e| e["@id"] == "Contract").unwrap()["@type"] =
        json!("AttributeDefinition");
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("unsupported typing"));
    let (mut model, library) = public_fixture();
    add_public_port(&mut model, "Controller", "invalidApi", "Contract");
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("must belong to a SEooC"));
}

#[test]
fn resolves_required_public_ports_to_the_original_contract() {
    let (mut model, library) = public_fixture();
    let mut conjugated = element("conjugated", "ConjugatedPortDefinition", Some("~Contract"));
    conjugated["originalPortDefinition"] = json!({"@id": "Contract"});
    model.push(conjugated);
    model.iter_mut().find(|e| e["@id"] == "api").unwrap()["portDefinition"] =
        json!([{"@id": "conjugated"}]);
    add_public_port(&mut model, "System", "providedApi", "Contract");
    let graph = convert(&model, &library).unwrap();
    assert_eq!(graph.components.len(), 5);
    let relations = &graph.components["Example.system"].relations;
    assert_eq!(relations.len(), 2);
    assert!(relations.iter().all(|r| r.target == "Example.Contract"));
    assert!(relations
        .iter()
        .any(|r| r.source_role == EndpointRole::Required));
    assert!(relations
        .iter()
        .any(|r| r.source_role == EndpointRole::Provided));
    for (property, value, message) in [
        (
            "originalPortDefinition",
            Value::Null,
            "missing originalPortDefinition",
        ),
        (
            "originalPortDefinition",
            json!({"@id": "missing"}),
            "Unresolved",
        ),
        (
            "originalPortDefinition",
            json!({"@id": "System"}),
            "ordinary PortDefinition",
        ),
    ] {
        let mut invalid = model.clone();
        invalid
            .iter_mut()
            .find(|e| e["@id"] == "conjugated")
            .unwrap()[property] = value;
        assert!(convert(&invalid, &library)
            .err()
            .unwrap()
            .to_string()
            .contains(message));
    }
}

#[test]
fn rejects_internal_contracts_and_public_interface_name_collisions() {
    let (mut model, library) = public_fixture();
    model
        .iter_mut()
        .find(|e| e["@id"] == "Contract-specialization")
        .unwrap()["superclassifier"] = json!({"@id": "InternalApiPortSCORE"});
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("PublicApiPortSCORE"));
    let (mut model, library) = public_fixture();
    model.push(element(
        "different-contract",
        "PortDefinition",
        Some("Contract"),
    ));
    model.last_mut().unwrap()["owner"] = json!({"@id": "package"});
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Ambiguous public interface"));
    model.pop();
    model.iter_mut().find(|e| e["@id"] == "seooc").unwrap()["declaredName"] = json!("Contract");
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Duplicate architecture path"));
}

#[test]
fn preserves_nested_packages_and_separates_same_leaf_contracts() {
    let (mut model, library) = public_fixture();
    model.push(element("outer", "Package", Some("Root")));
    model.iter_mut().find(|e| e["@id"] == "package").unwrap()["owner"] = json!({"@id": "outer"});
    model.push(element("other-package", "Package", Some("Platform")));
    model.last_mut().unwrap()["owner"] = json!({"@id": "outer"});
    definition(&mut model, "OtherContract", "PublicApiPortSCORE", &[]);
    let contract = model
        .iter_mut()
        .find(|e| e["@id"] == "OtherContract")
        .unwrap();
    contract["@type"] = json!("PortDefinition");
    contract["declaredName"] = json!("Contract");
    contract["owner"] = json!({"@id": "other-package"});
    add_public_port(&mut model, "System", "platformApi", "OtherContract");
    let graph = convert(&model, &library).unwrap();
    assert_eq!(graph.name, None);
    assert_eq!(
        graph.components["Root"].element_type,
        ComponentType::Package
    );
    assert_eq!(graph.components["Root"].stereotype, None);
    assert_eq!(
        graph.components["Root.Example"].parent_id.as_deref(),
        Some("Root")
    );
    assert_eq!(
        graph.components["Root.Example.system"].parent_id.as_deref(),
        Some("Root.Example")
    );
    assert_eq!(
        graph.components["Root.Example.system.controller.reader"]
            .name
            .as_deref(),
        Some("reader")
    );
    let bindings = &graph.components["Root.Example.system"].relations;
    assert_eq!(bindings.len(), 2);
    for id in ["Root.Example.Contract", "Root.Platform.Contract"] {
        assert!(graph.components.contains_key(id));
        assert!(bindings.iter().any(|r| r.target == id));
    }
    model.iter_mut().find(|e| e["@id"] == "outer").unwrap()["owner"] = json!({"@id": "package"});
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Cyclic package ownership"));
}

#[test]
fn preserves_design_package_and_checks_direct_child_composition() {
    let (mut model, library) = fixture();
    model.push(element("package", "Package", Some("Architecture")));
    model.iter_mut().find(|e| e["@id"] == "root").unwrap()["owner"] = json!({"@id": "package"});
    let graph = convert(&model, &library).unwrap();
    assert_eq!(graph.name.as_deref(), Some("design"));
    assert_eq!(graph.components.len(), 4);
    assert_eq!(
        graph.components["Architecture.system"].parent_id.as_deref(),
        Some("Architecture")
    );
    assert!(!graph.components.contains_key("Architecture.design"));
    model.iter_mut().find(|e| e["@id"] == "seooc").unwrap()["isComposite"] = json!(false);
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("must be composite"));
}

#[test]
fn expands_inherited_parts_and_reused_types_with_usage_paths() {
    let (mut model, library) = fixture();
    definition(&mut model, "DerivedController", "Controller", &[]);
    model.iter_mut().find(|e| e["@id"] == "component").unwrap()["definition"] =
        json!([{"@id": "DerivedController"}]);
    model.push(part("second-component", "backup", "DerivedController"));
    model.push(json!({
        "@id": "backup-membership", "@type": "FeatureMembership", "ownedRelationship": [],
        "ownedRelatedElement": [{"@id": "second-component"}]
    }));
    model.iter_mut().find(|e| e["@id"] == "System").unwrap()["ownedRelationship"]
        .as_array_mut()
        .unwrap()
        .push(json!({"@id": "backup-membership"}));
    let graph = convert(&model, &library).unwrap();
    assert_eq!(graph.components.len(), 5);
    assert_eq!(graph.name.as_deref(), Some("design"));
    for parent in ["system.controller", "system.backup"] {
        let unit = &graph.components[&format!("{parent}.reader")];
        assert_eq!(unit.parent_id.as_deref(), Some(parent));
        assert_eq!(unit.stereotype.as_deref(), Some("unit"));
    }
    model.reverse();
    assert_eq!(
        graph.components,
        convert(&model, &library).unwrap().components
    );
}

#[test]
fn existing_validator_accepts_hierarchy_and_rejects_unit_parenting() {
    use component_serializer::ComponentSerializer;
    use std::{env, fs, path::PathBuf};
    use validation::{read_profile_inputs, run_profile, Profile};

    let (mut model, library) = fixture();
    let output = PathBuf::from(env::var("TEST_TMPDIR").unwrap()).join("adapter-validation");
    fs::create_dir(&output).unwrap();
    let graph_path = output.join("architecture.comd");
    let inputs_path = output.join("inputs.json");
    fs::write(
        &inputs_path,
        json!({"component_diagrams": [graph_path]}).to_string(),
    )
    .unwrap();
    let validate = |model: &[Value]| {
        let graph = convert(model, &library).unwrap();
        fs::write(
            &graph_path,
            ComponentSerializer::serialize(
                &graph.components,
                graph.name.as_deref(),
                Some("model.json"),
            ),
        )
        .unwrap();
        let inputs =
            read_profile_inputs(Profile::ArchitecturalDesign, inputs_path.to_str().unwrap())
                .unwrap();
        let result = run_profile(Profile::ArchitecturalDesign, &inputs).unwrap();
        assert!(result.ran_validator);
        result.result
    };
    assert!(validate(&model).is_empty());
    model
        .iter_mut()
        .find(|e| e["@id"] == "Controller-specialization")
        .unwrap()["superclassifier"] = json!({"@id": "UnitSCORE"});
    assert!(!validate(&model).is_empty());
    fs::remove_dir_all(output).unwrap();
}

#[test]
fn rejects_missing_roots_and_unresolved_types() {
    let (mut model, library) = fixture();
    model.retain(|e| e["@id"] != "root");
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("found 0"));
    model.push(part("root", "design", "missing"));
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Unresolved"));
}

#[test]
fn rejects_duplicate_roots_and_paths() {
    let (mut model, library) = fixture();
    model.push(part("second-root", "other", "Design"));
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("found 2"));
    model.pop();
    model.push(part("second-unit", "reader", "Reader"));
    model.push(json!({
        "@id": "second-unit-membership", "@type": "FeatureMembership", "ownedRelationship": [],
        "ownedRelatedElement": [{"@id": "second-unit"}]
    }));
    model.iter_mut().find(|e| e["@id"] == "Controller").unwrap()["ownedRelationship"]
        .as_array_mut()
        .unwrap()
        .push(json!({"@id": "second-unit-membership"}));
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Duplicate architecture path"));
}

#[test]
fn rejects_recursive_composition_and_specialization() {
    let (mut model, library) = fixture();
    model.iter_mut().find(|e| e["@id"] == "unit").unwrap()["definition"] =
        json!([{"@id": "Controller"}]);
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Recursive part"));
    let (mut model, library) = fixture();
    model
        .iter_mut()
        .find(|e| e["@id"] == "Reader-specialization")
        .unwrap()["superclassifier"] = json!({"@id": "Reader"});
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Cyclic type"));
}

#[test]
fn rejects_unsupported_features_instead_of_dropping_them() {
    let (mut model, library) = fixture();
    model.iter_mut().find(|e| e["@id"] == "unit").unwrap()["@type"] = json!("AttributeUsage");
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("does not support AttributeUsage"));
}

#[test]
fn handles_memberships_and_redefinitions_regardless_of_implied_flag() {
    let (mut model, library) = fixture();
    model
        .iter_mut()
        .find(|e| e["@id"] == "Controller-unit-membership")
        .unwrap()["isImplied"] = json!(true);
    assert!(convert(&model, &library)
        .unwrap()
        .components
        .contains_key("system.controller.reader"));
    model.push(json!({
        "@id": "redefinition", "@type": "Redefinition", "ownedRelationship": [],
        "isImplied": true
    }));
    model.iter_mut().find(|e| e["@id"] == "Controller").unwrap()["ownedRelationship"]
        .as_array_mut()
        .unwrap()
        .push(json!({"@id": "redefinition"}));
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Part redefinition is not supported"));
}

#[test]
fn rejects_unsupported_interface_features_regardless_of_implied_flag() {
    let (mut model, library) = public_fixture();
    model.push(json!({
        "@id": "operation-membership", "@type": "FeatureMembership",
        "ownedRelationship": [], "isImplied": true
    }));
    model.iter_mut().find(|e| e["@id"] == "Contract").unwrap()["ownedRelationship"]
        .as_array_mut()
        .unwrap()
        .push(json!({"@id": "operation-membership"}));
    assert!(convert(&model, &library)
        .err()
        .unwrap()
        .to_string()
        .contains("Public interface features or redefinitions are not supported"));
}
