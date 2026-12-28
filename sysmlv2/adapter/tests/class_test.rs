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

use hierarchy_adapter::{adapt_designs, Library};

use super::{convert, failure, VOCABULARY};

#[test]
fn projects_referenced_library_api_from_api_design() {
    let library = format!(
        r"{VOCABULARY}
package Contracts {{
    private import SCOREArchitectureDefinitions::*;
    port def API :> InternalApiPortSCORE {{
        action def Op;
        in action call : Op;
    }}
    part def Unit :> UnitSCORE {{
        port api : ~API;
    }}
}}"
    );
    let graph = adapt_designs(
        Vec::new(),
        vec![("api.sysml".into(), "part unit : Contracts::Unit;".into())],
        Library::sources(vec![("contracts.sysml".into(), library)]),
    )
    .unwrap();
    assert!(graph.components.is_empty());
    assert_eq!(graph.api.entities.len(), 1);
    assert_eq!(graph.api.entities[0].id, "Contracts.API");
    assert_eq!(
        graph.api.entities[0].source_location.file.as_ref(),
        "contracts.sysml"
    );
}

#[test]
fn maps_empty_internal_interface_without_class_entities() {
    let graph = convert(
        r"
port def API :> InternalApiPortSCORE;
port def Derived :> API;
part def U :> UnitSCORE {
    port api : Derived;
}
part unit : U;
",
    )
    .unwrap();
    assert!(!graph.components.contains_key("Example.API"));
    assert!(graph.components.contains_key("Example.Derived"));
    assert!(graph.api.entities.is_empty());
}

#[test]
fn maps_inline_operations_and_sdk_parameter_kinds() {
    use class_diagram::ParameterDirection::{In, InOut, Out};

    let graph = convert(
        r"
part def Device;
port def Callback;
port def API :> InternalApiPortSCORE {
    out ref action call {
        in part device : Device;
        inout port callback : Callback;
        out ref result;
        attribute local;
    }
}
",
    )
    .unwrap();
    assert!(graph.components.is_empty());
    let method = &graph.api.entities[0].methods[0];
    assert_eq!(method.parameters.len(), 3);
    assert_eq!(
        method.parameters[0].param_type.as_ref().unwrap().raw_text,
        "Example::Device"
    );
    assert_eq!(
        method.parameters[1].param_type.as_ref().unwrap().raw_text,
        "Example::Callback"
    );
    assert_eq!(
        method
            .parameters
            .iter()
            .map(|parameter| parameter.direction)
            .collect::<Vec<_>>(),
        vec![Some(In), Some(InOut), Some(Out)]
    );
    assert_eq!(method.parameters[2].name, "result");
    assert!(method.parameters[2].param_type.is_none());
    assert!(method.return_type.is_none());
    assert!(method.modifiers.is_empty());
}

#[test]
fn preserves_operation_visibility() {
    use class_diagram::Visibility::{Private, Protected, Public};

    let graph = convert(
        r"
port def API :> InternalApiPortSCORE {
    action def Op;
    private in action secret : Op;
    protected in action restricted : Op;
    in action visible : Op;
}
",
    )
    .unwrap();
    assert_eq!(
        graph.api.entities[0]
            .methods
            .iter()
            .map(|method| method.visibility)
            .collect::<Vec<_>>(),
        vec![Private, Protected, Public],
    );
}

#[test]
fn preserves_redefined_operation_names_parameters_and_abstract_typing() {
    let graph = convert(
        r"
attribute def Number;
abstract action def Op {
    in attribute value : Number;
}
port def Base :> InternalApiPortSCORE {
    in action call : Op;
}
port def Derived :> Base {
    in action :>> call {
        in attribute :>> value;
    }
}
",
    )
    .unwrap();
    let interface = graph
        .api
        .entities
        .iter()
        .find(|entity| entity.name == "Derived")
        .unwrap();
    let method = &interface.methods[0];
    assert_eq!(method.name, "call");
    assert_eq!(
        method.modifiers,
        vec![class_diagram::MethodModifier::Abstract]
    );
    assert_eq!(method.parameters.len(), 1);
    assert_eq!(method.parameters[0].name, "value");
    assert_eq!(
        method.parameters[0].param_type.as_ref().unwrap().raw_text,
        "Example::Number",
    );
}

#[test]
fn maps_semantic_return_parameter_instead_of_output_name() {
    let graph = convert(
        r"
attribute def Number;
calc def Op {
    return : Number[0..1];
    out attribute result : Number;
}
port def API :> InternalApiPortSCORE {
    in calc call : Op;
}
",
    )
    .unwrap();
    let method = &graph.api.entities[0].methods[0];
    assert_eq!(method.parameters.len(), 1);
    assert_eq!(method.parameters[0].name, "result");
    assert_eq!(
        method.parameters[0].direction,
        Some(class_diagram::ParameterDirection::Out)
    );
    assert_eq!(
        method.return_type.as_ref().unwrap().raw_text,
        "Example::Number"
    );
    assert_eq!(method.return_multiplicity.as_deref(), Some("0..1"));
}

#[test]
fn maps_multiple_parameter_types_as_sysml_type_list() {
    let graph = convert(
        r"
item def First;
item def Second;
port def API :> InternalApiPortSCORE {
    ref action call {
        in ref value : First, Second;
    }
}
",
    )
    .unwrap();
    assert_eq!(
        graph.api.entities[0].methods[0].parameters[0]
            .param_type
            .as_ref()
            .unwrap()
            .raw_text,
        "Example::First, Example::Second",
    );
}

#[test]
fn maps_exact_multiplicities_without_adding_implicit_bounds() {
    for (range, expected) in [
        ("", None),
        ("[2..2]", Some("2")),
        ("[*]", Some("0..*")),
        ("[9007199254740993]", Some("9007199254740993")),
        (
            "[9007199254740993..9007199254740995]",
            Some("9007199254740993..9007199254740995"),
        ),
    ] {
        let graph = convert(&format!(
            r"
item def Data;
port def API :> InternalApiPortSCORE {{
    in action call {{
        in ref values : Data{range};
    }}
}}
",
        ))
        .unwrap();
        assert_eq!(
            graph.api.entities[0].methods[0].parameters[0]
                .multiplicity
                .as_deref(),
            expected,
            "{range}"
        );
    }
}

#[test]
fn rejects_finite_multiplicities_outside_integer_query_range() {
    for range in [
        "170141183460469231731687303715884105728".to_owned(),
        format!("0..1{}", "0".repeat(400)),
    ] {
        failure(
            &format!(
                r"
item def Data;
port def API :> InternalApiPortSCORE {{
    in action call {{
        out ref result : Data[{range}];
    }}
}}
",
            ),
            "SDK could not determine API parameter multiplicity as integer bounds",
        );
    }
}
