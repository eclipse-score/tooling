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

use component_diagram::{ComponentType, EndpointRole};
use hierarchy_adapter::{adapt, Library};

use super::{convert, failure, VOCABULARY};

#[test]
fn expands_top_level_seooc_component_and_unit_without_a_package() {
    let graph = adapt(
        r"private import SCOREArchitectureDefinitions::*;
part def S :> SEooCSCORE;
part def C :> ComponentSCORE;
part def U :> UnitSCORE;
part system : S;
part controller : C;
part reader : U;",
        Library::sources(vec![("score.sysml".into(), VOCABULARY.into())]),
        "model.sysml",
    )
    .unwrap();
    assert_eq!(graph.components.len(), 3);
    for (id, stereotype) in [
        ("system", "SEooC"),
        ("controller", "component"),
        ("reader", "unit"),
    ] {
        assert_eq!(graph.components[id].parent_id, None);
        assert_eq!(graph.components[id].stereotype.as_deref(), Some(stereotype));
    }
}

#[test]
fn expands_independent_design_and_seooc_usages() {
    let graph = convert(
        r"
part def System :> SEooCSCORE;
part def Design :> ArchitectureDesignSCORE {
    part system : System;
}
part a : Design;
part b : System;
",
    )
    .unwrap();
    assert_eq!(graph.components.len(), 4);
    for name in ["a", "b"] {
        assert_eq!(
            graph.components[&format!("Example.{name}")]
                .parent_id
                .as_deref(),
            Some("Example")
        );
    }
}

#[test]
fn exports_unstereotyped_typed_and_untyped_parts() {
    let graph = convert(
        r"
part def U :> UnitSCORE;
part def Other {
    part child;
}

part unit : U;
part untyped {
    part nested;
}
part typed : Other;
",
    )
    .unwrap();
    assert_eq!(
        graph.components["Example.unit"].stereotype.as_deref(),
        Some("unit")
    );
    assert_eq!(graph.components.len(), 6);
    for id in ["untyped", "untyped.nested", "typed", "typed.child"] {
        let node = &graph.components[&format!("Example.{id}")];
        assert_eq!(node.element_type, ComponentType::Component);
        assert!(node.stereotype.is_none());
    }
}

#[test]
fn exports_only_packages_containing_projected_nodes() {
    let graph = convert(
        r"
package Empty {}
package Types {
    part def Controller :> ComponentSCORE;
}
package Architecture {
    part controller : Types::Controller;
}
",
    )
    .unwrap();
    assert_eq!(graph.components.len(), 3);
    for id in ["Example", "Example.Architecture"] {
        assert_eq!(graph.components[id].element_type, ComponentType::Package);
        assert_eq!(graph.components[id].stereotype, None);
    }
    assert_eq!(
        graph.components["Example.Architecture"]
            .parent_id
            .as_deref(),
        Some("Example")
    );
    assert!(!graph.components.contains_key("Example.Empty"));
    assert!(!graph.components.contains_key("Example.Types"));
}

#[test]
fn preserves_quoted_names_without_identifier_restrictions() {
    let graph =
        convert("part def System :> SEooCSCORE; part 'not an identifier' : System;").unwrap();
    let node = &graph.components["Example.not an identifier"];
    assert_eq!(node.name.as_deref(), Some("not an identifier"));
    assert_eq!(node.parent_id.as_deref(), Some("Example"));
}

#[test]
fn expands_nested_design_namespaces() {
    let graph = convert(
        r"
part def D :> ArchitectureDesignSCORE;
part def Outer :> ArchitectureDesignSCORE {
    part inner : D;
}
part design : Outer;
",
    )
    .unwrap();
    assert_eq!(graph.components.len(), 3);
    assert_eq!(
        graph.components["Example.design.inner"]
            .parent_id
            .as_deref(),
        Some("Example.design")
    );
    assert_eq!(graph.components["Example.design.inner"].stereotype, None);
}

#[test]
fn expands_diamond_inheritance_for_reused_part_instances() {
    let graph = convert(
        r"
part def Reader :> UnitSCORE;
part def Base :> ComponentSCORE {
    part reader : Reader;
}
part def Left :> Base;
part def Right :> Base;
part def Derived :> Left, Right;
part def System :> SEooCSCORE {
    part primary : Derived;
    part backup : Derived;
}
part system : System;
",
    )
    .unwrap();
    assert_eq!(graph.components.len(), 6);
    for parent in ["Example.system.primary", "Example.system.backup"] {
        assert_eq!(
            graph.components[&format!("{parent}.reader")]
                .parent_id
                .as_deref(),
            Some(parent)
        );
    }
}

#[test]
fn rejects_missing_vocabulary_marker() {
    let library = VOCABULARY.replace(
        "abstract part def UnitSCORE :> ArchitectureElementSCORE;",
        "",
    );
    let error = adapt(
        "package P {}",
        Library::sources(vec![("score.sysml".into(), library)]),
        "model.sysml",
    )
    .err()
    .unwrap();
    assert!(error.to_string().contains("UnitSCORE"));
}

#[test]
fn rejects_unsupported_part_typing() {
    failure("part system : Missing;", "Unresolved");
    for source in [
        r"
part def Other;
part def Extra;
part multiple : Other, Extra;
",
        r"
part def U :> UnitSCORE;
part def Other;
part unit : U, Other;
",
    ] {
        failure(source, "at most one definition");
    }
    failure(
        r"
item def T;
part def S :> SEooCSCORE {
    part child : T;
}
part system : S;
",
        "PartDefinition",
    );
}

#[test]
fn rejects_conflicting_classifications() {
    failure(
        "part def T :> ComponentSCORE, UnitSCORE; part t : T;",
        "Conflicting",
    );
}

#[test]
fn rejects_noncomposite_children() {
    failure(
        r"
part def C :> ComponentSCORE;
part def S :> SEooCSCORE {
    ref part child : C;
}
part system : S;
",
        "must be composite",
    );
    failure("part parent { ref part child; }", "must be composite");
}

#[test]
fn rejects_recursive_composition_and_specialization() {
    failure(
        r"
part def S :> SEooCSCORE {
    part child : S;
}
part system : S;
",
        "Recursive part",
    );
    failure(
        "part def S :> SEooCSCORE, S; part system : S;",
        "cannot specialize itself",
    );
    failure(
        r"
part def A :> SEooCSCORE, B;
part def B :> A;
part system : A;
",
        "specialization",
    );
}

#[test]
fn rejects_duplicate_architecture_paths() {
    failure(
        r"
part def C :> ComponentSCORE;
part def S :> SEooCSCORE {
    part child : C;
}
part 'system.child' : C;
part system : S;
",
        "Duplicate architecture path",
    );
    failure(
        r"
port def API :> PublicApiPortSCORE;
part def S :> SEooCSCORE {
    port api : API;
}
part API : S;
",
        "Duplicate architecture path",
    );
}

#[test]
fn rejects_unsupported_features_and_redefinitions() {
    failure(
        r"
part def S :> SEooCSCORE {
    attribute value;
}
part system : S;
",
        "does not support AttributeUsage",
    );
    failure(
        r"
part def C :> ComponentSCORE;
part def Base :> SEooCSCORE {
    part child : C;
}
part def S :> Base {
    part child : C :>> child;
}
part system : S;
",
        "redefinition",
    );
}

#[test]
fn deduplicates_inherited_public_port_bindings() {
    let graph = convert(
        r"
port def Contract :> PublicApiPortSCORE;
part def Base :> SEooCSCORE {
    port api : Contract;
}
part def System :> Base {
    port otherApi : Contract;
}
part system : System;
",
    )
    .unwrap();
    let relations = &graph.components["Example.system"].relations;
    assert_eq!(relations.len(), 1);
    assert_eq!(relations[0].target, "Example.Contract");
}

#[test]
fn resolves_required_ports_to_original_and_keeps_both_roles() {
    let graph = convert(
        r"
port def BaseAPI :> PublicApiPortSCORE;
port def Contract :> BaseAPI;
part def Base :> SEooCSCORE {
    port required : ~Contract;
}
part def System :> Base {
    port provided : Contract;
}
part system : System;
",
    )
    .unwrap();
    let relations = &graph.components["Example.system"].relations;
    assert_eq!(relations.len(), 2);
    assert!(relations.iter().all(|r| r.target == "Example.Contract"));
    assert!(relations
        .iter()
        .any(|r| r.source_role == EndpointRole::Provided));
    assert!(relations
        .iter()
        .any(|r| r.source_role == EndpointRole::Required));
}

#[test]
fn preserves_nested_packages_and_separates_same_leaf_contracts() {
    let source = r"
package Root {
    package Platform {
        private import SCOREArchitectureDefinitions::*;
        port def Contract :> PublicApiPortSCORE;
    }
    package Example {
        private import SCOREArchitectureDefinitions::*;
        port def Contract :> PublicApiPortSCORE;
        part def System :> SEooCSCORE {
            port own : Contract;
            port platform : ~Platform::Contract;
        }
        part system : System;
    }
}";
    let graph = adapt(
        source,
        Library::sources(vec![("score.sysml".into(), VOCABULARY.into())]),
        "model.sysml",
    )
    .unwrap();
    assert_eq!(
        graph.components["Root.Example"].parent_id.as_deref(),
        Some("Root")
    );
    let relations = &graph.components["Root.Example.system"].relations;
    assert_eq!(relations.len(), 2);
    for id in ["Root.Example.Contract", "Root.Platform.Contract"] {
        assert!(graph.components.contains_key(id));
        assert!(relations.iter().any(|r| r.target == id));
    }
}

#[test]
fn inherits_internal_api_operations_and_port_bindings() {
    let graph = convert(
        r"
port def BaseAPI :> InternalApiPortSCORE {
    action def Operation;
    in action GetData : Operation;
}
port def API :> BaseAPI;
part def BaseUnit :> UnitSCORE {
    port api : ~API;
}
part def Unit :> BaseUnit;
part unit : Unit;
",
    )
    .unwrap();
    let node = &graph.components["Example.unit"];
    assert_eq!(node.relations[0].target, "Example.API");
    assert_eq!(node.relations[0].source_role, EndpointRole::Required);
    let interface = graph
        .api
        .entities
        .iter()
        .find(|entity| entity.id == "Example.API")
        .unwrap();
    assert_eq!(interface.methods[0].name, "GetData");
}

#[test]
fn rejects_public_ports_on_design_namespaces() {
    failure(
        r"
port def API :> PublicApiPortSCORE;
part def D :> ArchitectureDesignSCORE {
    port api : API;
}
part design : D;
",
        "cannot own public ports",
    );
}

#[test]
fn rejects_unsupported_public_typing_and_placement() {
    failure(
        r"
part def C :> ComponentSCORE;
part def S :> SEooCSCORE {
    port api : C;
}
part system : S;
",
        "PortUsage must be typed by PortDefinition",
    );
    failure(
        r"
port def API :> PublicApiPortSCORE;
part def C :> ComponentSCORE {
    port api : API;
}
part def S :> SEooCSCORE {
    part child : C;
}
part system : S;
",
        "must belong to a SEooC",
    );
    failure(
        r"
port def API :> PublicApiPortSCORE, InternalApiPortSCORE;
part def S :> SEooCSCORE {
    port api : API;
}
part system : S;
",
        "Conflicting",
    );
}

#[test]
fn rejects_public_interface_features() {
    failure(
        r"
port def API :> PublicApiPortSCORE {
    attribute value;
}
part def S :> SEooCSCORE {
    port api : API;
}
part system : S;
",
        "interface features",
    );
    failure(
        r"
port def Base :> PublicApiPortSCORE {
    attribute value;
}
port def API :> Base;
part def S :> SEooCSCORE {
    port api : API;
}
part system : S;
",
        "interface features",
    );
}

#[test]
fn resolves_inherited_ports_to_an_interface_owned_by_a_later_root_part() {
    let graph = convert(
        r"
part def Consumer :> UnitSCORE {
    port req : ~provider::Svc;
}
part consumer : Consumer;
part backup : Consumer;
part provider {
    port def Svc :> InternalApiPortSCORE;
    port p : Svc;
}
connect provider.p to consumer.req;
",
    )
    .unwrap();
    for id in ["Example.consumer", "Example.backup"] {
        let relations = &graph.components[id].relations;
        assert_eq!(relations.len(), 1);
        assert_eq!(relations[0].target, "Example.provider.Svc");
        assert_eq!(relations[0].source_role, EndpointRole::Required);
    }
    assert_eq!(
        graph.components["Example.provider.Svc"]
            .parent_id
            .as_deref(),
        Some("Example.provider")
    );
}

#[test]
fn validates_internal_connection_contracts_and_roles() {
    let source = r"
port def API :> InternalApiPortSCORE;
port def OtherAPI :> InternalApiPortSCORE;
part def Consumer :> UnitSCORE {
    port api : ~API;
}
part def Provider :> UnitSCORE {
    port api : API;
}
part def Pair :> ComponentSCORE {
    part consumer : Consumer;
    part provider : Provider;
    connect provider.api to consumer.api;
}
part primary : Pair;
part backup : Pair;
";
    let graph = convert(source).unwrap();
    for parent in ["primary", "backup"] {
        assert_eq!(
            graph.components[&format!("Example.{parent}.consumer")].relations[0].source_role,
            EndpointRole::Required
        );
        assert_eq!(
            graph.components[&format!("Example.{parent}.provider")].relations[0].source_role,
            EndpointRole::Provided
        );
    }
    failure(
        &source.replace("port api : ~API", "port api : API"),
        "opposite port roles",
    );
    failure(
        &source.replace("port api : ~API", "port api : ~OtherAPI"),
        "same API contract",
    );
}

#[test]
fn rejects_package_connections_with_invalid_contracts_or_roles() {
    let source = r"
port def API :> InternalApiPortSCORE;
port def OtherAPI :> InternalApiPortSCORE;
part def Provider :> UnitSCORE {
    port api : API;
}
part def Consumer :> UnitSCORE {
    port api : ~API;
}
part provider : Provider;
part consumer : Consumer;
connect provider.api to consumer.api;
";
    failure(
        &source.replace("port api : ~API", "port api : API"),
        "opposite port roles",
    );
    failure(
        &source.replace("port api : ~API", "port api : ~OtherAPI"),
        "same API contract",
    );
}
