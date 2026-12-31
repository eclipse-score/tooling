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
use crate::models::SequenceDiagramInputs;
use crate::ValidationResult;
use class_diagram::{ClassDiagram, FunctionArgument, TemplateParameter, TypeDescription};
use sequence_logic::{Block, Branch, BranchCase, MessageKind, Node, Parallel, ParallelBranch};

type Call<'a> = (Option<&'a str>, Option<&'a str>, &'a str, MessageKind);

fn validate(calls: &[Call]) -> ValidationResult {
    validate_against(calls, None)
}

/// `u1` provides `Service` and requires `Callback`, `u2` provides `Other`,
/// `u3` binds no interface.
fn validate_scoped(calls: &[Call]) -> ValidationResult {
    let mut setup_result = ValidationResult::default();
    let component = component_diagram(vec![
        unit("u1", &["Callback"], &["Service"]),
        unit("u2", &[], &["Other"]),
        unit_without_interfaces("u3"),
        interface("Service"),
        interface("Callback"),
        interface("Other"),
    ])
    .to_diagram_architecture(&mut setup_result);
    assert!(setup_result.is_empty(), "{:?}", setup_result.failures);

    validate_against(calls, Some(&component))
}

fn validate_against(
    calls: &[Call],
    component: Option<&ComponentDiagramArchitecture>,
) -> ValidationResult {
    let mut setup_result = ValidationResult::default();
    let sequence_index = sequence_of(
        vec![
            actor_participant("app"),
            external_participant("platform"),
            element_participant("u1"),
            element_participant("u2"),
            element_participant("u3"),
        ],
        calls,
    )
    .to_sequence_diagram_index(&mut setup_result);
    assert!(setup_result.is_empty(), "{:?}", setup_result.failures);

    validate_sequence_public_api_boundary(
        &sequence_index,
        &public_api_index(vec![
            ("Service", vec!["Run"]),
            ("Callback", vec![]),
            ("Other", vec!["Stop"]),
        ]),
        component,
    )
}

fn callback_interface(name: &str, operator_parameters: &[&str]) -> class_diagram::SimpleEntity {
    let mut callback = class_interface(name, None);
    callback.stereotypes.push("callback".to_string());
    let mut invoke = method("operator()");
    invoke.parameters = operator_parameters
        .iter()
        .map(|name| callback_parameter(name, "Value"))
        .collect();
    callback.methods.push(invoke);
    callback
}

/// `Callback` takes two arguments, `Notifier` one. `Register` and `Subscribe`
/// take one callback each; `Watch` takes a `Notifier` named like the
/// `Register` parameter.
fn callback_api_diagram() -> ClassDiagram {
    let mut service = class_interface("Service", None);
    for (name, parameter_name, callback_type) in [
        ("Register", "handler", "Callback"),
        ("Subscribe", "listener", "Notifier"),
        ("Watch", "handler", "Notifier"),
    ] {
        let mut operation = method(name);
        operation.parameters = vec![callback_parameter(parameter_name, callback_type)];
        service.methods.push(operation);
    }
    let mut configure = method("Configure");
    configure.parameters = vec![callback_parameter("handler", "Value")];
    service.methods.push(configure);

    ClassDiagram {
        name: "public_api".to_string(),
        entities: vec![
            callback_interface("Callback", &["connection", "message"]),
            callback_interface("Notifier", &["value"]),
            service,
        ],
        ..ClassDiagram::default()
    }
}

fn callback_parameter(name: &str, ty: &str) -> FunctionArgument {
    FunctionArgument {
        name: name.to_string(),
        param_type: Some(TypeDescription::from(ty)),
        direction: None,
        multiplicity: None,
        is_variadic: false,
        is_pack_expansion: false,
    }
}

fn validate_callback_calls(calls: &[Call]) -> ValidationResult {
    let raw_sequence = sequence_of(callback_participants(), calls);
    validate_callback_sequence(&raw_sequence, &["Callback"])
}

fn callback_participants() -> Vec<sequence_logic::SequenceParticipant> {
    vec![
        actor_participant("app"),
        actor_participant("other"),
        element_participant("u1"),
    ]
}

/// `u1` provides and requires the given interfaces.
fn validate_callback_unit(
    raw_sequence: &SequenceDiagramInputs,
    required: &[&str],
    provided: &[&str],
) -> ValidationResult {
    validate_callback_unit_with_api(raw_sequence, required, provided, callback_api_diagram())
}

fn validate_callback_unit_with_api(
    raw_sequence: &SequenceDiagramInputs,
    required: &[&str],
    provided: &[&str],
    api: ClassDiagram,
) -> ValidationResult {
    let mut setup_result = ValidationResult::default();
    let sequence_index = raw_sequence.to_sequence_diagram_index(&mut setup_result);
    assert!(setup_result.is_empty(), "{:?}", setup_result.failures);

    let public_api = PublicApiIndex::build_index(&[api]);
    let mut entities = vec![unit("u1", required, provided)];
    let names: std::collections::BTreeSet<_> = required.iter().chain(provided).collect();
    entities.extend(names.into_iter().map(|name| interface(name)));
    let component = component_diagram(entities).to_diagram_architecture(&mut setup_result);
    assert!(setup_result.is_empty(), "{:?}", setup_result.failures);

    validate_sequence_public_api_boundary(&sequence_index, &public_api, Some(&component))
}

/// `u1` provides `Service` and requires the given callback interfaces.
fn validate_callback_sequence(
    raw_sequence: &SequenceDiagramInputs,
    required_callbacks: &[&str],
) -> ValidationResult {
    validate_callback_unit(raw_sequence, required_callbacks, &["Service"])
}

fn interaction(sender: &str, receiver: &str, message: &str) -> Node {
    Node::Interaction(sequence_logic::Interaction {
        sender: Some(sender.to_string().into()),
        receiver: Some(receiver.to_string().into()),
        message: parser_core::call_label_parser::label(MessageKind::AsynchCall, message)
            .expect("valid message label"),
        kind: MessageKind::AsynchCall,
        source_location: dummy_source_location(),
    })
}

fn structured_interaction(
    sender: &str,
    receiver: &str,
    raw: &str,
    method: &str,
    arguments: &[&str],
) -> Node {
    let mut node = interaction(sender, receiver, &format!("{method}()"));
    if let Node::Interaction(call) = &mut node {
        let label = std::sync::Arc::make_mut(&mut call.message);
        label.raw_label = raw.to_string();
        label.arguments = arguments
            .iter()
            .map(|argument| (*argument).into())
            .collect();
    }
    node
}

fn register(actor: &str, method: &str, callback: &str) -> Node {
    interaction(actor, "u1", &format!("{method}({callback})"))
}

fn invoke(actor: &str, callback: &str) -> Node {
    interaction("u1", actor, &format!("{callback}(connection, message)"))
}

fn alternatives(cases: Vec<Vec<Node>>) -> Node {
    Node::Branch(Branch {
        cases: cases
            .into_iter()
            .map(|items| BranchCase {
                condition: None,
                block: Block { items },
                source_location: dummy_source_location(),
            })
            .collect(),
    })
}

fn validate_nodes(nodes: Vec<Node>) -> ValidationResult {
    let mut raw_sequence = sequence_of(callback_participants(), &[]);
    raw_sequence.diagrams[0].root.items = nodes;
    validate_callback_sequence(&raw_sequence, &["Callback"])
}

fn assert_passes(result: &ValidationResult) {
    assert!(result.failures.is_empty(), "{:?}", result.failures);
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
fn qualified_actor_call_resolves_against_the_named_interface() {
    for label in [
        "Service::Run()",
        "Service<T>::Run(Handle)",
        "ns::Service<a::B, C>::Run(x)",
        "::Service::Run",
    ] {
        let result = validate(&[(Some("app"), Some("u1"), label, MessageKind::SynchCall)]);
        assert!(result.failures.is_empty(), "{label}: {:?}", result.failures);
        let result = validate_scoped(&[(Some("app"), Some("u1"), label, MessageKind::SynchCall)]);
        assert!(result.failures.is_empty(), "{label}: {:?}", result.failures);
    }
}

#[test]
fn reports_qualified_actor_call_to_a_method_of_another_interface() {
    let result = validate(&[(
        Some("app"),
        Some("u1"),
        "Other<T>::Run()",
        MessageKind::SynchCall,
    )]);

    assert_single_failure(&result, "\"Other<T>::Run\" from actor call");
    let result = validate_scoped(&[(
        Some("app"),
        Some("u1"),
        "Other::Run()",
        MessageKind::SynchCall,
    )]);

    assert_single_failure(&result, "\"Other::Run\" from actor call");
}

#[test]
fn actor_call_to_declared_public_api_operation_passes() {
    let validation_result = validate(&[(Some("app"), Some("u1"), "Run()", MessageKind::SynchCall)]);

    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

#[test]
fn reports_actor_call_to_operation_missing_in_public_api() {
    let validation_result =
        validate(&[(Some("app"), Some("u1"), "Runn()", MessageKind::SynchCall)]);

    assert_eq!(validation_result.failures.len(), 1);
    assert!(validation_result.failures[0].contains("not found in the public API diagram"));
    assert!(validation_result.failures[0].contains("\"app\" -> \"u1\" : \"Runn\""));
    assert!(validation_result.failures[0].contains("Did you mean method \"Run\"?"));
}

#[test]
fn callback_may_be_labelled_with_public_api_interface_name() {
    let validation_result =
        validate(&[(Some("u1"), Some("app"), "Callback", MessageKind::AsynchCall)]);

    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

#[test]
fn reports_callback_without_public_api_declaration() {
    let validation_result =
        validate(&[(Some("u1"), Some("app"), "Notify()", MessageKind::SynchCall)]);

    assert_eq!(validation_result.failures.len(), 1);
    assert!(validation_result.failures[0].contains("allback \"Notify\""));
}

#[test]
fn callback_suggestion_names_interface_or_method() {
    let validation_result =
        validate(&[(Some("u1"), Some("app"), "Callbak", MessageKind::AsynchCall)]);

    assert_eq!(validation_result.failures.len(), 1);
    assert!(
        validation_result.failures[0].contains("Did you mean interface or method \"Callback\"?")
    );
}

#[test]
fn external_system_and_gate_messages_are_not_checked() {
    let validation_result = validate(&[
        (
            Some("u1"),
            Some("platform"),
            "Send()",
            MessageKind::SynchCall,
        ),
        (
            Some("platform"),
            Some("u1"),
            "Receive()",
            MessageKind::AsynchCall,
        ),
        (None, Some("u1"), "Trigger()", MessageKind::SynchCall),
        (Some("u1"), None, "Emit()", MessageKind::SynchCall),
    ]);

    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

#[test]
fn replies_are_not_checked_as_calls() {
    let validation_result = validate(&[
        (Some("app"), Some("u1"), "Run()", MessageKind::SynchCall),
        (Some("u1"), Some("app"), "result", MessageKind::Reply),
    ]);

    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

#[test]
fn repeated_calls_are_reported_once() {
    let validation_result = validate(&[
        (Some("app"), Some("u1"), "Runn()", MessageKind::SynchCall),
        (Some("app"), Some("u1"), "Runn()", MessageKind::SynchCall),
    ]);

    assert_eq!(validation_result.failures.len(), 1);
}

#[test]
fn incoming_call_deduplication_preserves_qualifier_spelling() {
    for (first, second) in [
        (
            "ns::Unknown<T>::Missing()",
            "ns :: Unknown< T >::Missing(value)",
        ),
        (
            "ns :: Unknown< T >::Missing()",
            "ns::Unknown<T>::Missing(value)",
        ),
    ] {
        let validation_result = validate(&[
            (Some("app"), Some("u1"), first, MessageKind::SynchCall),
            (Some("app"), Some("u1"), second, MessageKind::SynchCall),
        ]);
        assert_eq!(
            validation_result.failures.len(),
            2,
            "{:?}",
            validation_result.failures
        );
        assert!(validation_result.failures[0].contains(first.trim_end_matches("()")));
    }
}

#[test]
fn actor_call_is_checked_against_interfaces_the_element_provides() {
    let validation_result = validate_scoped(&[
        (Some("app"), Some("u1"), "Run()", MessageKind::SynchCall),
        (Some("app"), Some("u2"), "Stop()", MessageKind::SynchCall),
    ]);

    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

#[test]
fn reports_actor_call_to_operation_of_another_elements_interface() {
    let validation_result =
        validate_scoped(&[(Some("app"), Some("u1"), "Stop()", MessageKind::SynchCall)]);

    assert_eq!(validation_result.failures.len(), 1);
    assert!(validation_result.failures[0].contains("not found in the public API diagram"));
    assert!(validation_result.failures[0]
        .contains("\"u1\" provides public API interface(s) \"Service\"; none declares the method"));
}

#[test]
fn callback_is_checked_against_interfaces_the_element_requires() {
    let validation_result = validate_scoped(&[
        (Some("u1"), Some("app"), "Callback", MessageKind::AsynchCall),
        (Some("u1"), Some("app"), "Service", MessageKind::AsynchCall),
    ]);

    assert_eq!(validation_result.failures.len(), 1);
    assert!(validation_result.failures[0].contains("allback \"Service\""));
    assert!(validation_result.failures[0].contains(
        "\"u1\" requires public API interface(s) \"Callback\"; the label names none of them or their methods"
    ));
}

#[test]
fn element_without_public_interface_falls_back_to_the_whole_public_api() {
    let validation_result = validate_scoped(&[
        (Some("app"), Some("u3"), "Stop()", MessageKind::SynchCall),
        (Some("app"), Some("u3"), "Missing()", MessageKind::SynchCall),
    ]);

    assert_eq!(validation_result.failures.len(), 1);
    assert!(validation_result.failures[0].contains("\"Missing\""));
    assert!(!validation_result.failures[0].contains("provides public API"));
}

#[test]
fn callback_parameter_name_resolves_and_checks_operator_arity() {
    let valid = validate_callback_calls(&[(
        Some("u1"),
        Some("app"),
        "handler(connection, message)",
        MessageKind::AsynchCall,
    )]);
    assert!(valid.failures.is_empty(), "{:?}", valid.failures);

    let templated = validate_callback_calls(&[(
        Some("u1"),
        Some("app"),
        "handler<int>(connection, message)",
        MessageKind::AsynchCall,
    )]);
    assert!(templated.failures.is_empty(), "{:?}", templated.failures);

    let invalid = validate_callback_calls(&[(
        Some("u1"),
        Some("app"),
        "handler(connection)",
        MessageKind::AsynchCall,
    )]);
    assert_eq!(invalid.failures.len(), 1);
    assert!(invalid.failures[0].contains("operator() takes 2 argument(s)"));
}

#[test]
fn registered_callback_name_binds_by_registration_argument_position() {
    let validation_result = validate_callback_calls(&[
        (
            Some("app"),
            Some("u1"),
            "Register(on_message)",
            MessageKind::SynchCall,
        ),
        (
            Some("u1"),
            Some("app"),
            "on_message(connection, message)",
            MessageKind::AsynchCall,
        ),
    ]);

    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

fn template_parameter(name: &str, is_pack: bool) -> TemplateParameter {
    TemplateParameter::Type {
        name: name.to_string(),
        is_pack,
        default_type: None,
    }
}

fn api_with_register_templates(templates: Vec<Option<Vec<TemplateParameter>>>) -> ClassDiagram {
    let mut api = callback_api_diagram();
    let service = api
        .entities
        .iter_mut()
        .find(|entity| entity.name == "Service")
        .unwrap();
    let register = service
        .methods
        .iter()
        .find(|method| method.name == "Register")
        .unwrap()
        .clone();
    service.methods.retain(|method| method.name != "Register");
    for template_parameters in templates {
        let mut overload = register.clone();
        overload.template_parameters = template_parameters;
        service.methods.push(overload);
    }
    api
}

fn validate_template_calls(api: ClassDiagram, calls: Vec<Node>) -> ValidationResult {
    let sequence = single_diagram(calls);
    validate_callback_unit_with_api(&sequence, &["Callback", "Notifier"], &["Service"], api)
}

#[test]
fn unknown_and_pack_template_candidates_prevent_overflow() {
    let one = Some(vec![template_parameter("T", false)]);
    for other in [None, Some(vec![template_parameter("Ts", true)])] {
        let api = api_with_register_templates(vec![one.clone(), other]);
        let result = validate_template_calls(
            api,
            vec![
                interaction("app", "u1", "Register<int, long>(cb)"),
                invoke("app", "cb"),
            ],
        );
        assert_passes(&result);
    }
}

#[test]
fn template_overload_filtering_selects_callback_type() {
    let mut api = api_with_register_templates(vec![Some(vec![template_parameter("T", false)])]);
    let service = api
        .entities
        .iter_mut()
        .find(|entity| entity.name == "Service")
        .unwrap();
    let mut overload = service
        .methods
        .iter()
        .find(|method| method.name == "Register")
        .unwrap()
        .clone();
    overload.template_parameters = Some(vec![
        template_parameter("T", false),
        template_parameter("U", false),
    ]);
    overload.parameters = vec![callback_parameter("handler", "Notifier")];
    service.methods.push(overload);
    let result = validate_template_calls(
        api,
        vec![
            interaction("app", "u1", "Register<int, long>(cb)"),
            interaction("u1", "app", "cb(value)"),
        ],
    );
    assert_passes(&result);
}

#[test]
fn registered_callback_must_return_to_registering_actor() {
    let validation_result = validate_callback_calls(&[
        (
            Some("app"),
            Some("u1"),
            "Register(on_message)",
            MessageKind::SynchCall,
        ),
        (
            Some("u1"),
            Some("other"),
            "on_message(connection, message)",
            MessageKind::AsynchCall,
        ),
    ]);

    assert_eq!(validation_result.failures.len(), 1);
    assert!(validation_result.failures[0].contains("different actor"));
    assert!(validation_result.failures[0].contains("registered by actor \"app\""));
}

#[test]
fn legacy_interface_callback_label_keeps_existing_validation() {
    let validation_result = validate_callback_calls(&[(
        Some("u1"),
        Some("app"),
        "Callback(one)",
        MessageKind::AsynchCall,
    )]);

    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

#[test]
fn callback_registration_in_branch_is_visible_after_branch() {
    let mut raw_sequence = sequence_of(
        vec![
            actor_participant("app"),
            actor_participant("other"),
            element_participant("u1"),
        ],
        &[(
            Some("app"),
            Some("u1"),
            "Register(on_message)",
            MessageKind::SynchCall,
        )],
    );
    let registration = raw_sequence.diagrams[0].root.items.remove(0);
    raw_sequence.diagrams[0].root.items = vec![
        Node::Branch(Branch {
            cases: vec![BranchCase {
                condition: Some("registered".to_string()),
                block: Block {
                    items: vec![registration],
                },
                source_location: dummy_source_location(),
            }],
        }),
        Node::Interaction(sequence_logic::Interaction {
            sender: Some("u1".to_string().into()),
            receiver: Some("app".to_string().into()),
            message: parser_core::call_label_parser::label(
                MessageKind::AsynchCall,
                "on_message(connection, message)",
            )
            .expect("valid message label"),
            kind: MessageKind::AsynchCall,
            source_location: dummy_source_location(),
        }),
    ];

    let validation_result = validate_callback_sequence(&raw_sequence, &["Callback"]);
    assert!(
        validation_result.failures.is_empty(),
        "{:?}",
        validation_result.failures
    );
}

#[test]
fn alternatives_that_all_rebind_a_name_are_not_ambiguous() {
    assert_passes(&validate_nodes(vec![
        register("app", "Register", "cb"),
        alternatives(vec![
            vec![register("other", "Register", "cb")],
            vec![register("other", "Register", "cb")],
        ]),
        invoke("other", "cb"),
    ]));
}

#[test]
fn alternatives_registering_different_actors_make_the_name_ambiguous() {
    let result = validate_nodes(vec![
        alternatives(vec![
            vec![register("app", "Register", "cb")],
            vec![register("other", "Register", "cb")],
        ]),
        invoke("app", "cb"),
    ]);

    assert_single_failure(&result, "registered callback binding is ambiguous");
}

#[test]
fn optional_registration_keeps_the_earlier_binding_as_candidate() {
    let result = validate_nodes(vec![
        register("app", "Register", "cb"),
        alternatives(vec![vec![register("other", "Register", "cb")]]),
        invoke("app", "cb"),
    ]);

    assert_single_failure(&result, "registered callback binding is ambiguous");
}

#[test]
fn parallel_branch_overrides_only_what_it_changes() {
    let parallel = Node::Parallel(Parallel {
        branches: vec![
            ParallelBranch {
                label: None,
                block: Block {
                    items: vec![register("other", "Register", "cb")],
                },
                source_location: dummy_source_location(),
            },
            ParallelBranch {
                label: None,
                block: Block { items: vec![] },
                source_location: dummy_source_location(),
            },
        ],
    });

    assert_passes(&validate_nodes(vec![
        register("app", "Register", "cb"),
        parallel,
        invoke("other", "cb"),
    ]));
}

#[test]
fn later_registration_replaces_the_earlier_one() {
    assert_passes(&validate_nodes(vec![
        register("app", "Register", "cb"),
        register("other", "Register", "cb"),
        invoke("other", "cb"),
    ]));

    let result = validate_nodes(vec![
        register("app", "Register", "cb"),
        register("other", "Register", "cb"),
        invoke("app", "cb"),
    ]);
    assert_single_failure(&result, "different actor");
}

#[test]
fn reregistration_with_another_callback_type_is_checked_again() {
    let mut raw_sequence = sequence_of(callback_participants(), &[]);
    raw_sequence.diagrams[0].root.items = vec![
        register("app", "Register", "cb"),
        invoke("app", "cb"),
        register("app", "Subscribe", "cb"),
        invoke("app", "cb"),
    ];

    let result = validate_callback_sequence(&raw_sequence, &["Callback", "Notifier"]);
    assert_single_failure(&result, "operator() takes 1 argument(s)");
}

#[test]
fn registrations_do_not_cross_diagrams() {
    let mut raw_sequence = sequence_of(callback_participants(), &[]);
    let mut second = raw_sequence.diagrams[0].clone();
    raw_sequence.diagrams[0].root.items = vec![register("app", "Register", "cb")];
    second.root.items = vec![invoke("app", "cb")];
    raw_sequence.diagrams.push(second);

    let result = validate_callback_sequence(&raw_sequence, &["Callback"]);
    assert_single_failure(&result, "not found in the public API diagram");
}

#[test]
fn callback_type_must_be_required_by_the_calling_element() {
    let by_registration = validate_nodes(vec![
        register("app", "Subscribe", "cb"),
        interaction("u1", "app", "cb(value)"),
    ]);
    assert_single_failure(
        &by_registration,
        "callback type is not required by the calling element",
    );

    let by_parameter_name = validate_nodes(vec![interaction("u1", "app", "listener(value)")]);
    assert_single_failure(
        &by_parameter_name,
        "callback type is not required by the calling element",
    );
}

#[test]
fn parameter_name_of_several_required_callback_types_is_ambiguous() {
    let mut raw_sequence = sequence_of(callback_participants(), &[]);
    raw_sequence.diagrams[0].root.items = vec![interaction("u1", "app", "handler(a, b)")];

    let result = validate_callback_sequence(&raw_sequence, &["Callback", "Notifier"]);
    assert_single_failure(&result, "callback parameter name is ambiguous");
}

#[test]
fn ellipsis_argument_is_a_placeholder() {
    assert_passes(&validate_nodes(vec![
        interaction("u1", "app", "handler(...)"),
        interaction("u1", "app", "handler(x, ...)"),
        interaction("u1", "app", "handler(x, y, ...)"),
        register("app", "Register", "cb"),
        interaction("u1", "app", "cb(x, y, ...)"),
        interaction("app", "u1", "Register(...)"),
        interaction("app", "u1", "Register(..., cb)"),
    ]));

    let wrong_actor = validate_nodes(vec![
        register("app", "Register", "cb"),
        interaction("u1", "other", "cb(x, ...)"),
    ]);
    assert_single_failure(&wrong_actor, "different actor");
    assert_eq!(
        wrong_actor.failures[0].rule(),
        "sequence-public-api.callback-wrong-actor"
    );

    let not_required = validate_nodes(vec![
        register("app", "Subscribe", "cb"),
        interaction("u1", "app", "cb(x, ...)"),
    ]);
    assert_single_failure(&not_required, "callback type is not required");
    assert_eq!(
        not_required.failures[0].rule(),
        "sequence-public-api.callback-not-required"
    );

    let ambiguous = validate_nodes(vec![
        alternatives(vec![
            vec![register("app", "Register", "cb")],
            vec![register("other", "Register", "cb")],
        ]),
        interaction("u1", "app", "cb(x, ...)"),
    ]);
    assert_single_failure(&ambiguous, "registered callback binding is ambiguous");
    assert_eq!(
        ambiguous.failures[0].rule(),
        "sequence-public-api.ambiguous-callback-binding"
    );
}

#[test]
fn repeated_identical_callback_calls_are_reported_once() {
    let result = validate_nodes(vec![
        interaction("u1", "app", "handler(one)"),
        interaction("u1", "app", "handler(one)"),
    ]);

    assert_single_failure(&result, "operator() takes 2 argument(s)");
}

#[test]
fn registration_at_non_callback_parameter_hints_missing_callback_type() {
    let result = validate_nodes(vec![
        register("app", "Configure", "cb"),
        invoke("app", "cb"),
    ]);

    assert_single_failure(&result, "no callback-typed parameter");
}

fn two_diagrams(first: Vec<Node>, second: Vec<Node>) -> SequenceDiagramInputs {
    let mut raw_sequence = sequence_of(callback_participants(), &[]);
    let mut other = raw_sequence.diagrams[0].clone();
    raw_sequence.diagrams[0].root.items = first;
    other.root.items = second;
    raw_sequence.diagrams.push(other);
    raw_sequence
}

fn single_diagram(nodes: Vec<Node>) -> SequenceDiagramInputs {
    let mut raw_sequence = sequence_of(callback_participants(), &[]);
    raw_sequence.diagrams[0].root.items = nodes;
    raw_sequence
}

#[test]
fn registration_binds_when_the_callee_provides_only_non_public_interfaces() {
    let raw_sequence = single_diagram(vec![register("app", "Register", "cb"), invoke("app", "cb")]);

    assert_passes(&validate_callback_unit(
        &raw_sequence,
        &["Callback"],
        &["Internal"],
    ));
}

#[test]
fn callback_invocation_falls_back_when_the_caller_requires_only_non_public_interfaces() {
    let raw_sequence = single_diagram(vec![register("app", "Register", "cb"), invoke("app", "cb")]);

    assert_passes(&validate_callback_unit(
        &raw_sequence,
        &["Internal"],
        &["Service"],
    ));
}

#[test]
fn misplaced_registration_hint_ignores_other_diagrams() {
    let raw_sequence = two_diagrams(
        vec![register("app", "Configure", "cb")],
        vec![invoke("app", "cb")],
    );

    let result = validate_callback_sequence(&raw_sequence, &["Callback"]);

    assert_single_failure(&result, "not found in the public API diagram");
    assert!(
        !result.failures[0].contains("no callback-typed parameter"),
        "{:?}",
        result.failures
    );
}

#[test]
fn registered_value_named_like_an_api_method_is_still_checked() {
    let wrong_actor = single_diagram(vec![
        register("app", "Register", "Register"),
        invoke("other", "Register"),
    ]);
    let wrong_actor = validate_callback_sequence(&wrong_actor, &["Callback", "Service"]);
    assert_single_failure(&wrong_actor, "different actor");

    let wrong_arity = single_diagram(vec![
        register("app", "Register", "Register"),
        interaction("u1", "app", "Register(connection)"),
    ]);
    let wrong_arity = validate_callback_sequence(&wrong_arity, &["Callback", "Service"]);
    assert_single_failure(&wrong_arity, "operator() takes 2 argument(s)");

    let valid = single_diagram(vec![
        register("app", "Register", "Register"),
        invoke("app", "Register"),
    ]);
    assert_passes(&validate_callback_sequence(
        &valid,
        &["Callback", "Service"],
    ));
}

#[test]
fn unregistered_name_prefers_scoped_api_method_over_callback_parameter() {
    let mut api = callback_api_diagram();
    let service = api
        .entities
        .iter_mut()
        .find(|entity| entity.id == "Service")
        .unwrap();
    service.methods.push(method("handler"));
    let unregistered = single_diagram(vec![interaction("u1", "app", "handler(one)")]);
    assert_passes(&validate_callback_unit_with_api(
        &unregistered,
        &["Callback", "Service"],
        &["Service"],
        api.clone(),
    ));
    let scoped_out =
        validate_callback_unit_with_api(&unregistered, &["Callback"], &["Service"], api);
    assert_single_failure(&scoped_out, "operator() takes 2 argument(s)");
}

#[test]
fn registration_inside_break_is_not_visible_after_it() {
    let early_exit = Node::EarlyExit(sequence_logic::EarlyExit {
        reason: None,
        block: Block {
            items: vec![register("app", "Register", "cb")],
        },
        source_location: dummy_source_location(),
    });

    let result = validate_nodes(vec![early_exit, invoke("app", "cb")]);

    assert_single_failure(&result, "not found in the public API diagram");
}

#[test]
fn registration_argument_unwraps_move_forward_and_address_of() {
    for argument in ["std::move(cb)", "&cb", "std::forward<Callback>(cb)"] {
        assert_passes(&validate_nodes(vec![
            structured_interaction(
                "app",
                "u1",
                &format!("Register({argument})"),
                "Register",
                &[argument],
            ),
            invoke("app", "cb"),
        ]));
    }

    let result = validate_nodes(vec![
        structured_interaction("app", "u1", "Register(wrap(cb))", "Register", &["wrap(cb)"]),
        invoke("app", "cb"),
    ]);
    assert_single_failure(&result, "not found in the public API diagram");
}
