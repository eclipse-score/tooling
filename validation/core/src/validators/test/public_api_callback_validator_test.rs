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

use super::super::fixtures::*;
use super::*;
use class_diagram::{ClassDiagram, EntityType, FunctionArgument, SimpleEntity, TypeDescription};

fn callback(name: &str, operators: usize) -> SimpleEntity {
    let mut entity = class_interface(name, None);
    entity.stereotypes.push("callback".to_string());
    entity.methods = (0..operators)
        .map(|arity| {
            let mut operator = method("operator()");
            operator.parameters = (0..arity)
                .map(|position| parameter(position, "int"))
                .collect();
            operator
        })
        .collect();
    entity
}

fn parameter(position: usize, param_type: &str) -> FunctionArgument {
    FunctionArgument {
        name: format!("p{position}"),
        param_type: Some(TypeDescription::from(param_type)),
        direction: None,
        multiplicity: None,
        is_variadic: false,
        is_pack_expansion: false,
    }
}

fn taking(callback_type: &str) -> SimpleEntity {
    let mut service = class_interface("Service", None);
    let mut register = method("Register");
    register.parameters = vec![parameter(0, callback_type)];
    service.methods.push(register);
    service
}

fn validate(entities: Vec<SimpleEntity>) -> ValidationResult {
    let diagram = ClassDiagram {
        name: "public_api".to_string(),
        entities,
        ..ClassDiagram::default()
    };
    validate_public_api_callbacks(&PublicApiIndex::build_index(&[diagram]))
}

fn assert_single_failure(result: &ValidationResult, expected: &str) {
    assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
    assert!(
        result.failures[0].contains(expected),
        "{:?}",
        result.failures
    );
}

#[test]
fn used_callback_with_one_operator_passes() {
    let result = validate(vec![callback("Handler", 1), taking("Handler")]);

    assert!(result.failures.is_empty(), "{:?}", result.failures);
}

#[test]
fn callback_stereotype_on_class_fails() {
    let mut handler = callback("Handler", 1);
    handler.entity_type = EntityType::Class;

    let result = validate(vec![handler, taking("Handler")]);

    assert_single_failure(&result, "not an interface");
}

#[test]
fn callback_without_operator_fails() {
    let result = validate(vec![callback("Handler", 0), taking("Handler")]);

    assert_single_failure(&result, "without a public operator()");
}

#[test]
fn callback_with_overloaded_operator_fails() {
    let result = validate(vec![callback("Handler", 2), taking("Handler")]);

    assert_single_failure(&result, "several operator() overloads");
}

#[test]
fn callback_used_by_class_method_passes() {
    let mut service = taking("Handler");
    service.entity_type = EntityType::Class;

    let result = validate(vec![callback("Handler", 1), service]);

    assert!(result.failures.is_empty(), "{:?}", result.failures);
}

#[test]
fn unused_callback_fails() {
    let result = validate(vec![
        callback("Handler", 1),
        class_interface("Service", None),
    ]);

    assert_single_failure(&result, "not used by any public API method");
}
