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

use super::*;
use crate::models::type_names::normalize_parameter_type;
use crate::models::ClassDiagramInputs;
use class_diagram::{
    ClassDiagram, EntityType, FreeFunctionDecl, FunctionArgument, MemberVariable, Method,
    MethodModifier, QualifiedTypeName, RelationType, Relationship, SimpleEntity, TypeArgument,
    TypeDescription, TypeExpr, TypeNameSegment, Visibility,
};
use source_location::SourceLocation;
use std::sync::Once;

struct TestLogger;

impl log::Log for TestLogger {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, _record: &log::Record<'_>) {}

    fn flush(&self) {}
}

static LOGGER: TestLogger = TestLogger;
static INIT_LOGGER: Once = Once::new();

fn enable_trace_diagnostics() {
    INIT_LOGGER.call_once(|| {
        let _ = log::set_logger(&LOGGER);
    });
    log::set_max_level(log::LevelFilter::Trace);
}

fn method(name: &str) -> Method {
    Method {
        name: name.to_string(),
        is_conversion: false,
        return_type: None,
        return_multiplicity: None,
        source_location: SourceLocation::new("test.puml", 1),
        visibility: Visibility::Public,
        parameters: Vec::new(),
        template_parameters: None,
        modifiers: Vec::new(),
    }
}

fn method_with_return_type(name: &str, return_type: &str) -> Method {
    Method {
        return_type: Some(return_type.into()),
        ..method(name)
    }
}

fn method_with_parameter_types(name: &str, parameter_types: &[&str]) -> Method {
    Method {
        parameters: parameter_types
            .iter()
            .map(|parameter_type| FunctionArgument {
                name: String::new(),
                param_type: Some((*parameter_type).into()),
                direction: None,
                multiplicity: None,
                is_variadic: false,
                is_pack_expansion: false,
            })
            .collect(),
        ..method(name)
    }
}

fn parameter(name: &str, param_type: &str, is_pack_expansion: bool) -> FunctionArgument {
    FunctionArgument {
        name: name.to_string(),
        param_type: Some(param_type.into()),
        direction: None,
        multiplicity: None,
        is_variadic: false,
        is_pack_expansion,
    }
}

fn named_type(segments: &[&str]) -> TypeExpr {
    TypeExpr::NamedType(QualifiedTypeName {
        segments: segments
            .iter()
            .map(|segment| TypeNameSegment::Identifier((*segment).to_string()))
            .collect(),
        is_global: false,
    })
}

fn structured_parameter(name: &str, raw_text: &str, expression: TypeExpr) -> FunctionArgument {
    FunctionArgument {
        param_type: Some(TypeDescription {
            raw_text: raw_text.to_string(),
            expression: Some(expression),
        }),
        ..parameter(name, raw_text, false)
    }
}

fn entity(id: &str, methods: Vec<&str>) -> SimpleEntity {
    entity_in_namespace(id, None, methods)
}

fn variable(name: &str, data_type: &str) -> MemberVariable {
    MemberVariable {
        name: name.to_string(),
        data_type: Some(data_type.into()),
        visibility: Visibility::Private,
        is_static: false,
        source_location: SourceLocation::new("test.puml", 1),
    }
}

fn relationship(source: &str, target: &str, relation_type: RelationType) -> Relationship {
    Relationship {
        source: source.to_string(),
        target: target.to_string(),
        relation_type,
        source_multiplicity: None,
        target_multiplicity: None,
        source_location: SourceLocation::new("test.puml", 1),
    }
}

fn entity_in_namespace(
    id: &str,
    enclosing_namespace_id: Option<&str>,
    methods: Vec<&str>,
) -> SimpleEntity {
    SimpleEntity {
        id: id.to_string(),
        name: id.rsplit('.').next().unwrap_or(id).to_string(),
        enclosing_namespace_id: enclosing_namespace_id.map(str::to_string),
        stereotypes: Vec::new(),
        entity_type: EntityType::Class,
        template_kind: ClassTemplateKind::NonTemplate,
        type_aliases: Vec::new(),
        variables: Vec::new(),
        methods: methods.into_iter().map(method).collect(),
        template_parameters: None,
        enum_literals: Vec::new(),
        relationships: Vec::new(),
        source_location: SourceLocation::new("test.puml", 1),
    }
}

fn index(entities: Vec<SimpleEntity>) -> ClassEntityIndex {
    let diagrams: ClassDiagramInputs = vec![ClassDiagram {
        source: None,
        name: "unit".to_string(),
        entities,
        free_functions: Vec::new(),
        namespace_type_aliases: Vec::new(),
    }];
    ClassEntityIndex::build_diagram_index(&diagrams, &mut ValidationResult::default())
}

fn index_with_free_functions(free_functions: Vec<FreeFunctionDecl>) -> ClassEntityIndex {
    let diagrams: ClassDiagramInputs = vec![ClassDiagram {
        source: None,
        name: "unit".to_string(),
        entities: Vec::new(),
        free_functions,
        namespace_type_aliases: Vec::new(),
    }];
    ClassEntityIndex::build_diagram_index(&diagrams, &mut ValidationResult::default())
}

fn free_function(name: &str, parameter_types: &[&str]) -> FreeFunctionDecl {
    FreeFunctionDecl {
        name: name.to_string(),
        enclosing_namespace_id: None,
        return_type: Some("void".into()),
        return_multiplicity: None,
        parameters: parameter_types
            .iter()
            .map(|parameter_type| parameter("", parameter_type, false))
            .collect(),
        template_parameters: None,
        source_location: SourceLocation::new("test.puml", 1),
    }
}

#[test]
fn specialization_base_id_strips_only_the_class_template_arguments() {
    assert_eq!(
        specialization_base_id(
            "amp::Outer<Policy>::move_only_function<ReturnType (ArgTypes...), Capacity>"
        ),
        "amp::Outer<Policy>::move_only_function"
    );
    assert_eq!(
        specialization_base_id("amp::move_only_function"),
        "amp::move_only_function"
    );
    assert_eq!(
        specialization_base_id("amp::Outer<Policy>::move_only_function"),
        "amp::Outer<Policy>::move_only_function"
    );
}

#[test]
fn trailing_template_arguments_start_finds_only_the_final_argument_list() {
    assert_eq!(trailing_template_arguments_start("amp::Box<int>"), Some(8));
    assert_eq!(
        trailing_template_arguments_start("amp::Outer<Policy>::Box<int>"),
        Some("amp::Outer<Policy>::Box".len())
    );
    assert_eq!(trailing_template_arguments_start("amp::Box"), None);
    assert_eq!(
        trailing_template_arguments_start("amp::Outer<Policy>::Box"),
        None
    );
}

#[test]
fn specialization_matching_requires_the_complete_qualified_base_id() {
    assert!(specialization_matches_design(
        "amp::move_only_function<ReturnType (ArgTypes...), Capacity, Alignment>",
        "amp::move_only_function"
    ));
    assert!(!specialization_matches_design(
        "amp::move_only_function_extra<ReturnType (ArgTypes...), Capacity, Alignment>",
        "amp::move_only_function"
    ));
    assert!(!specialization_matches_design(
        "other::move_only_function<ReturnType (ArgTypes...), Capacity, Alignment>",
        "amp::move_only_function"
    ));
}

#[test]
fn qualified_name_normalization_preserves_id_values_but_equates_separators() {
    assert_eq!(
        normalize_qualified_name("amp.move_only_function"),
        normalize_qualified_name("amp::move_only_function")
    );
}

#[test]
fn conversion_alias_names_match_without_expansion() {
    let mut owner = entity("ns.Owner", vec![]);
    owner.type_aliases.push(TypeAlias {
        alias: "pointer".into(),
        original_type: "PointedType*".into(),
        template_parameters: None,
        source_location: Default::default(),
    });
    for (ty, expected) in [
        ("pointer", "pointer"),
        ("Owner::pointer", "pointer"),
        ("::ns::Owner::pointer", "pointer"),
        ("other::Owner::pointer", "other::Owner::pointer"),
        ("pointer<T>", "pointer<T>"),
        ("pointer&", "pointer&"),
        ("PointedType *", "PointedType*"),
    ] {
        assert_eq!(normalize_conversion_type_name(&owner, ty), expected);
    }

    owner
        .methods
        .push(method_with_return_type("operator pointer", "pointer"));
    owner.methods[0].is_conversion = true;
    let design = index(vec![owner.clone()]);
    // Both local and explicitly owner-qualified conversion names match.
    owner.methods[0].name = "operator ns::Owner::pointer".into();
    owner.methods[0].return_type = Some("ns::Owner::pointer".into());
    let result = validate_class_design_implementation(&design, &index(vec![owner]));
    assert!(result.is_empty(), "{:?}", result.failures);
}

#[test]
fn method_key_normalizes_parameter_types_and_marks_variadic_parameters() {
    let mut method = method("dispatch");
    method.parameters = vec![
        parameter("mode", "std::uint8_t", false),
        parameter("args", "vehicle.Payload", true),
    ];

    assert_eq!(
        method_key(&method),
        "dispatch(uint8_t, vehicle::Payload...)"
    );

    method.modifiers = vec![MethodModifier::Const, MethodModifier::Noexcept];
    assert_eq!(
        method_key(&method),
        "dispatch(uint8_t, vehicle::Payload...) const"
    );
}

#[test]
fn free_function_key_normalizes_qualified_name_and_parameters() {
    let function = FreeFunctionDecl {
        name: "Dispatch".to_string(),
        enclosing_namespace_id: Some("vehicle.core".to_string()),
        return_type: Some("void".into()),
        return_multiplicity: None,
        parameters: vec![
            parameter("mode", "std::uint8_t", false),
            parameter("args", "vehicle.Payload", true),
        ],
        template_parameters: None,
        source_location: SourceLocation::new("test.puml", 1),
    };

    assert_eq!(
        free_function_key(&function),
        "vehicle::core::Dispatch(uint8_t, vehicle::Payload...)"
    );
}

#[test]
fn uml_parameter_multiplicities_do_not_affect_cpp_matching_or_overload_identity() {
    let implementation = method_with_parameter_types("update", &["T"]);
    for value in ["0..1", "0..*", "1..*", "*", "2..5"] {
        let mut design = implementation.clone();
        design.parameters[0].multiplicity = Some(value.to_string());
        assert_eq!(method_key(&design), method_key(&implementation));
        assert!(parameters_match(
            &design.parameters,
            &implementation.parameters,
        ));
        let design_function = FreeFunctionDecl {
            name: "update".to_string(),
            parameters: design.parameters.clone(),
            ..Default::default()
        };
        let implementation_function = FreeFunctionDecl {
            parameters: implementation.parameters.clone(),
            ..design_function.clone()
        };
        assert_eq!(
            free_function_key(&design_function),
            free_function_key(&implementation_function),
        );
        for result in validate_callable_pair(vec![design.clone()], vec![implementation.clone()]) {
            assert!(result.is_empty(), "{value}: {:?}", result.failures);
        }
        // UML annotations do not relax the actual type comparison.
        design.parameters[0].param_type = Some("T*".into());
        assert!(!parameters_match(
            &design.parameters,
            &implementation.parameters,
        ));
        for result in validate_callable_pair(vec![design], vec![implementation.clone()]) {
            assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
            assert!(result.failures[0].contains("parameter type"));
        }
    }
}

#[test]
fn method_parameter_formatting_includes_count_names_types_and_variadic_marker() {
    let parameters = vec![
        parameter("mode", "int", false),
        parameter("args", "IngArg&&", true),
    ];

    assert_eq!(
        format_parameter_count(&parameters),
        "2 parameters (mode: int, args: IngArg&&...)"
    );
}

#[test]
fn template_parameter_matching_allows_trailing_declarations_and_omitted_names() {
    let ty = |name: &str, is_pack| TemplateParameter::Type {
        name: name.to_string(),
        default_type: None,
        is_pack,
    };
    let value = |name: &str, value_type: &str, is_pack| TemplateParameter::NonType {
        name: name.to_string(),
        value_type: value_type.to_string(),
        is_pack,
    };
    let nested = |name: &str, inner| TemplateParameter::Template {
        name: name.to_string(),
        parameters: vec![inner],
        is_pack: false,
    };
    let assert_match = |design, implementation, expected| {
        assert_eq!(
            template_parameters_match(&design, &implementation),
            expected,
            "design: {design:?}, implementation: {implementation:?}",
        );
    };

    // Only nonempty declaration lists allow trailing omission; names stay positional.
    for (design, implementation, expected) in [
        (None, None, true),
        (None, Some(vec![ty("T", false)]), false),
        (Some(vec![]), None, false),
        (Some(vec![]), Some(vec![]), true),
        (Some(vec![]), Some(vec![ty("T", false)]), false),
        (
            Some(vec![ty("T", false)]),
            Some(vec![ty("T", false), ty("U", false)]),
            true,
        ),
        (
            Some(vec![ty("T", false)]),
            Some(vec![ty("U", false), ty("T", false)]),
            false,
        ),
        (Some(vec![ty("", false)]), Some(vec![]), false),
        (
            Some(vec![ty("T", false), ty("", false)]),
            Some(vec![ty("U", false), ty("", false)]),
            false,
        ),
        (
            Some(vec![ty("T", false), ty("", false)]),
            Some(vec![ty("", false), ty("", false)]),
            false,
        ),
        (
            Some(vec![ty("T", false), ty("", false)]),
            Some(vec![ty("", false), ty("T", false)]),
            false,
        ),
        (
            Some(vec![ty("T", false), ty("", false)]),
            Some(vec![ty("T", false)]),
            false,
        ),
        (
            Some(vec![ty("", false), value("", "int", false)]),
            Some(vec![value("N", "int", false), ty("T", false)]),
            false,
        ),
    ] {
        assert_match(design, implementation, expected);
    }

    // Each parameter rule is checked alone and after a matching prefix parameter.
    // An empty name is unnamed; is_pack is explicit in both constructors.
    for (design, implementation, expected) in [
        // Type names: omission is allowed only on the design side.
        (ty("", false), ty("", false), true),
        (ty("", false), ty("T", false), true),
        (ty("T", false), ty("T", false), true),
        (ty("T", false), ty("U", false), false),
        (ty("T", false), ty("", false), false),
        // Packs and parameter kinds remain constrained even without a name.
        (ty("", true), ty("Ts", true), true),
        (ty("", false), ty("Ts", true), false),
        (ty("", true), ty("T", false), false),
        (ty("", false), value("N", "int", false), false),
        // Non-type parameters compare normalized types, names and pack flags.
        (value("", "int", false), value("N", "int", false), true),
        (value("", "int", false), value("N", "long", false), false),
        (
            value("", "unsigned  long", false),
            value("N", "unsigned long", false),
            true,
        ),
        (
            value("N", "unsigned\t long   *", false),
            value("N", "unsigned long*", false),
            true,
        ),
        (
            value("N", "const\t Widget   &", false),
            value("N", "const Widget&", false),
            true,
        ),
        (
            value("N", "size_t", false),
            value("N", " ::std::size_t \t", false),
            true,
        ),
        (
            value("", "vehicle.Payload*", false),
            value("P", " vehicle::Payload * ", false),
            true,
        ),
        (
            value("N", "size_t", false),
            value("M", "std::size_t", false),
            false,
        ),
        (
            value("", "size_t", true),
            value("Ns", "std::size_t", false),
            false,
        ),
        (
            value("", "size_t", false),
            value("Ns", "std::size_t", true),
            false,
        ),
    ] {
        assert_match(
            Some(vec![design.clone()]),
            Some(vec![implementation.clone()]),
            expected,
        );
        // Trailing omission must not weaken any explicitly written entry.
        assert_match(
            Some(vec![design.clone()]),
            Some(vec![implementation.clone(), ty("Extra", false)]),
            expected,
        );
        assert_match(
            Some(vec![ty("T", false), design]),
            Some(vec![ty("T", false), implementation]),
            expected,
        );
    }

    // Template-template parameters apply the same constraints recursively.
    for (design, implementation, expected) in [
        // Template-template parameters allow omitted outer and inner design names.
        (nested("", ty("", false)), nested("C", ty("U", false)), true),
        // An explicit outer template-template parameter name must match.
        (
            nested("C", ty("", false)),
            nested("D", ty("U", false)),
            false,
        ),
        // An explicit nested parameter name must also match recursively.
        (
            nested("C", ty("T", false)),
            nested("C", ty("U", false)),
            false,
        ),
        // Omitting nested names does not allow a different nested parameter kind.
        (
            nested("", ty("", false)),
            nested("C", value("N", "int", false)),
            false,
        ),
        // Value-type normalization also applies recursively.
        (
            nested("", nested("", value("", "size_t", false))),
            nested("C", nested("D", value("N", " std::size_t ", false))),
            true,
        ),
    ] {
        assert_match(Some(vec![design]), Some(vec![implementation]), expected);
    }
}

#[test]
fn type_parameter_defaults_constrain_only_explicit_design_defaults() {
    let alias = |default_type: Option<&str>| TypeAlias {
        alias: "Alias".to_string(),
        original_type: "int".into(),
        template_parameters: Some(vec![TemplateParameter::Type {
            name: "T".to_string(),
            is_pack: false,
            default_type: default_type.map(Into::into),
        }]),
        source_location: SourceLocation::new("test.puml", 1),
    };
    let alias_index = |alias: TypeAlias, namespace_scope| {
        let mut diagram = ClassDiagram {
            source: None,
            name: "unit".to_string(),
            entities: Vec::new(),
            free_functions: Vec::new(),
            namespace_type_aliases: Vec::new(),
        };
        if namespace_scope {
            diagram.namespace_type_aliases.push(NamespaceTypeAlias {
                type_alias: alias,
                enclosing_namespace_id: Some("Foo".to_string()),
            });
        } else {
            let mut owner = entity("Foo", vec![]);
            owner.type_aliases.push(alias);
            diagram.entities.push(owner);
        }
        ClassEntityIndex::build_diagram_index(&[diagram], &mut ValidationResult::default())
    };

    for (design, implementation, expected) in [
        (None, None, true),
        (None, Some("long"), true),
        (Some("int"), Some("int"), true),
        (Some("int*"), Some("const int*"), false),
        (Some("std::less<K>"), Some("::std::less<K>"), true),
        (Some("std::less<K>"), Some("std::greater<K>"), false),
        (Some("int"), None, false),
        (Some("Tag<\"a  b\">"), Some("Tag<\"a b\">"), false),
    ] {
        let design = alias(design);
        let implementation = alias(implementation);
        assert_eq!(
            template_parameters_match(
                &design.template_parameters,
                &implementation.template_parameters
            ),
            expected,
            "design: {design:?}, implementation: {implementation:?}"
        );
        for namespace_scope in [false, true] {
            let result = validate_class_design_implementation(
                &alias_index(design.clone(), namespace_scope),
                &alias_index(implementation.clone(), namespace_scope),
            );
            assert_eq!(result.is_empty(), expected, "{:?}", result.failures);
            if !expected {
                assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
                assert!(result.failures[0].contains("Template parameters of type alias"));
            }
        }
    }
}

#[test]
fn repeated_namespace_type_aliases_are_checked_once() {
    let alias_index = |types: &[&str]| {
        let diagrams: ClassDiagramInputs = types
            .iter()
            .enumerate()
            .map(|(index, original_type)| ClassDiagram {
                source: None,
                name: format!("unit_{index}"),
                entities: Vec::new(),
                free_functions: Vec::new(),
                namespace_type_aliases: vec![NamespaceTypeAlias {
                    enclosing_namespace_id: Some("Foo".to_string()),
                    type_alias: TypeAlias {
                        alias: "Alias".to_string(),
                        original_type: (*original_type).into(),
                        source_location: SourceLocation::new(format!("design_{index}.puml"), 1),
                        ..Default::default()
                    },
                }],
            })
            .collect();
        ClassEntityIndex::build_diagram_index(&diagrams, &mut ValidationResult::default())
    };

    let design = alias_index(&["int", "int", "int"]);
    for (implementation_types, expected_failure) in [
        (vec![], Some("missing from the C++ implementation")),
        (vec!["long"], Some("Original type of namespace type alias")),
        (vec!["int"], None),
    ] {
        let result =
            validate_class_design_implementation(&design, &alias_index(&implementation_types));
        if let Some(expected_failure) = expected_failure {
            assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
            assert!(
                result.failures[0].contains(expected_failure),
                "{:?}",
                result.failures
            );
            assert!(
                result.failures[0].contains("Foo::Alias"),
                "{:?}",
                result.failures
            );
        } else {
            assert!(result.is_empty(), "{:?}", result.failures);
        }
    }

    let result = validate_class_design_implementation(
        &alias_index(&["int", "int", "long"]),
        &alias_index(&[]),
    );
    assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
    assert!(
        result.failures[0].contains("conflicting definition"),
        "{:?}",
        result.failures
    );
    assert!(!result.failures[0].contains("missing from the C++ implementation"));
}

#[test]
fn namespace_type_alias_namespace_is_case_sensitive() {
    let alias_index = |namespace: &str| {
        let diagrams: ClassDiagramInputs = vec![ClassDiagram {
            source: None,
            name: "unit".to_string(),
            entities: Vec::new(),
            free_functions: Vec::new(),
            namespace_type_aliases: vec![NamespaceTypeAlias {
                enclosing_namespace_id: Some(namespace.to_string()),
                type_alias: TypeAlias {
                    alias: "Alias".to_string(),
                    original_type: "int".into(),
                    source_location: SourceLocation::new("test.puml", 1),
                    ..Default::default()
                },
            }],
        }];
        ClassEntityIndex::build_diagram_index(&diagrams, &mut ValidationResult::default())
    };

    let same_case = validate_class_design_implementation(&alias_index("Foo"), &alias_index("Foo"));
    assert!(same_case.is_empty(), "{:?}", same_case.failures);

    let mismatch_case =
        validate_class_design_implementation(&alias_index("Foo"), &alias_index("foo"));
    assert_eq!(
        mismatch_case.failures.len(),
        1,
        "{:?}",
        mismatch_case.failures
    );
    let failure = &mismatch_case.failures[0];
    let failure_lower = failure.to_string().to_lowercase();
    assert!(
        failure_lower.contains("namespace of type alias \"alias\" differs"),
        "{failure}"
    );
    assert!(failure.contains("\"Foo::Alias\""), "{failure}");
    assert!(failure.contains("\"foo::Alias\""), "{failure}");
    assert!(
        !failure.contains("missing from the C++ implementation"),
        "{failure}"
    );
}

#[test]
fn template_parameter_formatting_handles_kinds_packs_and_lists() {
    let assert_declaration = |parameter: &TemplateParameter, expected: &str| {
        assert_eq!(
            render_template_parameter_content(parameter),
            expected,
            "parameter: {parameter:?}"
        );
        let nested = TemplateParameter::Template {
            name: "Factory".to_string(),
            parameters: vec![parameter.clone()],
            is_pack: false,
        };
        assert_eq!(
            render_template_parameters(&Some(vec![nested])),
            format!("[\"template <{expected}> typename Factory\"]"),
            "nested parameter: {parameter:?}"
        );
    };

    // Type parameters use declarations when nested and shorthand at the top level.
    for (name, is_pack, declaration, shorthand) in [
        ("", false, "typename", ""),
        ("T", false, "typename T", "T"),
        ("", true, "typename...", "..."),
        ("Ts", true, "typename... Ts", "Ts..."),
    ] {
        let parameter = TemplateParameter::Type {
            name: name.to_string(),
            default_type: None,
            is_pack,
        };
        assert_declaration(&parameter, declaration);
        assert_eq!(
            render_template_parameter(&parameter),
            format!("\"{shorthand}\""),
            "parameter: {parameter:?}"
        );
    }

    // Non-type parameters trim outer whitespace without normalizing type spelling.
    for (value_type, name, is_pack, expected) in [
        (" \tint\t ", "", false, "int"),
        (" \tint\t ", "N", false, "int N"),
        (" \tint\t ", "", true, "int..."),
        (" \tint\t ", "Ns", true, "int... Ns"),
        (" \t::std::size_t\t ", "Ns", true, "::std::size_t... Ns"),
        (" unsigned  long ", "N", false, "unsigned  long N"),
    ] {
        let parameter = TemplateParameter::NonType {
            name: name.to_string(),
            value_type: value_type.to_string(),
            is_pack,
        };
        assert_declaration(&parameter, expected);
        assert_eq!(
            render_template_parameter(&parameter),
            format!("\"{expected}\""),
            "parameter: {parameter:?}"
        );
    }

    // Template-template parameters use declarations at every nesting level.
    for (name, is_pack, expected) in [
        ("", false, "template <typename> typename"),
        ("C", false, "template <typename> typename C"),
        ("", true, "template <typename> typename..."),
        ("Cs", true, "template <typename> typename... Cs"),
    ] {
        let parameter = TemplateParameter::Template {
            name: name.to_string(),
            parameters: vec![TemplateParameter::Type {
                name: String::new(),
                default_type: None,
                is_pack: false,
            }],
            is_pack,
        };
        assert_declaration(&parameter, expected);
        assert_eq!(
            render_template_parameter(&parameter),
            format!("\"{expected}\""),
            "parameter: {parameter:?}"
        );
    }

    // Mixed lists preserve order and combine all three parameter kinds.
    let template_parameters = Some(vec![
        TemplateParameter::Type {
            name: "T".to_string(),
            default_type: None,
            is_pack: true,
        },
        TemplateParameter::NonType {
            name: "Capacity".to_string(),
            value_type: "unsigned long".to_string(),
            is_pack: false,
        },
        TemplateParameter::Template {
            name: "Factory".to_string(),
            parameters: vec![TemplateParameter::NonType {
                name: "Size".to_string(),
                value_type: "int".to_string(),
                is_pack: false,
            }],
            is_pack: false,
        },
    ]);
    assert_eq!(
        render_template_parameters(&template_parameters),
        "[\"T...\", \"unsigned long Capacity\", \"template <int Size> typename Factory\"]"
    );
}

#[test]
fn relationship_helpers_normalize_namespace_separators() {
    let relationship = relationship(
        "vehicle.Engine",
        "vehicle.Manufacturer",
        RelationType::Composition,
    );

    assert_eq!(
        relationship_key(&relationship),
        "vehicle::Engine -> vehicle::Manufacturer"
    );
    assert_eq!(
        relationship_display_name(&relationship),
        "vehicle::Engine -> Composition -> vehicle::Manufacturer"
    );
}

#[test]
fn parameter_const_normalization_composes_with_unique_prefix_matching() {
    let design = index(vec![SimpleEntity {
        methods: vec![
            method_with_parameter_types("run", &["const int"]),
            method_with_parameter_types("run", &["int", "bool"]),
        ],
        ..entity("Sample", vec![])
    }]);
    let implementation = index(vec![SimpleEntity {
        methods: vec![
            method_with_parameter_types("run", &["int"]),
            method_with_parameter_types("run", &["const int", "bool"]),
        ],
        ..entity("Sample", vec![])
    }]);
    let result = validate_class_design_implementation(&design, &implementation);
    assert!(result.is_empty(), "{:?}", result.failures);

    let design = index_with_free_functions(vec![free_function("run", &["int* const"])]);
    let implementation = index_with_free_functions(vec![free_function("run", &["int*", "bool"])]);
    let result = validate_class_design_implementation(&design, &implementation);
    assert!(result.is_empty(), "{:?}", result.failures);
}

#[test]
fn parameter_expression_prefix_matching_composes_with_const_fallback() {
    let mut design = parameter("value", "const Map<const K>", false);
    let argument = TypeArgument::Type(TypeExpr::Const(Box::new(named_expression("K"))));
    design.param_type.as_mut().unwrap().expression = Some(TypeExpr::Const(Box::new(
        template_expression("Map", vec![argument.clone()]),
    )));
    let mut implementation = parameter("value", "Map<const K, V>", false);
    implementation.param_type.as_mut().unwrap().expression = Some(template_expression(
        "Map",
        vec![argument, TypeArgument::Type(named_expression("V"))],
    ));
    assert!(parameter_types_match(
        &[design.clone()],
        &[implementation.clone()],
    ));
    assert!(parameter_differences(&[design.clone()], &[implementation.clone()]).is_empty());

    implementation.param_type.as_mut().unwrap().expression = Some(map_expression(&["K", "V"]));
    assert!(!parameter_types_match(
        &[design.clone()],
        &[implementation.clone()],
    ));
    assert_eq!(
        parameter_differences(&[design.clone()], &[implementation.clone()]).len(),
        1
    );

    assert!(parameter_types_match(
        &[parameter("value", "const Map<K>", false)],
        &[parameter("value", "Map<K>", false)],
    ));
}

#[test]
fn parameter_matching_keeps_template_actuals_and_literals_strict() {
    for (design, implementation) in [
        ("Map<K, V>", "Map<K, V, Allocator>"),
        ("const int*", "int*"),
        ("Tag<\"a  b\">", "Tag<\"a b\">"),
        ("Tag<\"a * b\">", "Tag<\"a* b\">"),
    ] {
        assert!(!parameter_types_match(
            &[parameter("", design, false)],
            &[parameter("", implementation, false)],
        ));
        assert_eq!(
            parameter_differences(
                &[parameter("", design, false)],
                &[parameter("", implementation, false)],
            )
            .len(),
            1,
        );
    }
    assert!(!optional_types_match(
        &Some("const int".into()),
        &Some("int".into()),
    ));
    assert!(!parameter_types_match(&[], &[parameter("", "int", false)]));
}

#[test]
fn structural_suffix_matching_preserves_type_shape() {
    let ref_to = |segments: &[&str]| TypeExpr::Reference(Box::new(named_type(segments)));
    let design = structured_parameter("data", "storage::Payload&", ref_to(&["storage", "Payload"]));
    let implementation = structured_parameter(
        "data",
        "vehicle::storage::Payload&",
        ref_to(&["vehicle", "storage", "Payload"]),
    );
    assert!(parameter_types_match(
        std::slice::from_ref(&design),
        &[implementation],
    ));
    assert!(parameter_types_match(
        &[structured_parameter(
            "data",
            "const Payload",
            TypeExpr::Const(Box::new(named_type(&["Payload"]))),
        )],
        &[structured_parameter(
            "data",
            "vehicle::Payload",
            named_type(&["vehicle", "Payload"]),
        )],
    ));

    let different_namespace = structured_parameter(
        "data",
        "vehicle::transport::Payload&",
        ref_to(&["vehicle", "transport", "Payload"]),
    );
    assert!(!parameter_types_match(
        std::slice::from_ref(&design),
        &[different_namespace],
    ));
    assert!(!parameter_types_match(
        &[structured_parameter(
            "data",
            "vehicle::storage::Payload&",
            ref_to(&["vehicle", "storage", "Payload"]),
        )],
        &[structured_parameter(
            "data",
            "Payload&",
            ref_to(&["Payload"]),
        )],
    ));

    for different_shape in [
        TypeExpr::Pointer(Box::new(named_type(&["vehicle", "storage", "Payload"]))),
        TypeExpr::RValueReference(Box::new(named_type(&["vehicle", "storage", "Payload"]))),
        TypeExpr::Reference(Box::new(TypeExpr::Const(Box::new(named_type(&[
            "vehicle", "storage", "Payload",
        ]))))),
    ] {
        assert!(!parameter_types_match(
            std::slice::from_ref(&design),
            &[structured_parameter(
                "data",
                "different structured type",
                different_shape,
            )],
        ));
    }

    let template_parameter = |base: &[&str], element: &[&str]| TypeExpr::Template {
        name: QualifiedTypeName {
            segments: base
                .iter()
                .map(|segment| TypeNameSegment::Identifier((*segment).to_string()))
                .collect(),
            is_global: false,
        },
        arguments: vec![TypeArgument::Type(named_type(element))],
    };
    assert!(parameter_types_match(
        &[structured_parameter(
            "items",
            "vector<Payload>",
            template_parameter(&["vector"], &["Payload"]),
        )],
        &[structured_parameter(
            "items",
            "std::vector<vehicle::Payload>",
            template_parameter(&["std", "vector"], &["vehicle", "Payload"]),
        )],
    ));
    assert!(!parameter_types_match(
        &[structured_parameter(
            "items",
            "vector<int>",
            TypeExpr::Template {
                name: QualifiedTypeName {
                    segments: vec![TypeNameSegment::Identifier("vector".to_string())],
                    is_global: false,
                },
                arguments: vec![TypeArgument::Type(TypeExpr::Builtin("int".to_string()))],
            },
        )],
        &[structured_parameter(
            "items",
            "vector<float>",
            TypeExpr::Template {
                name: QualifiedTypeName {
                    segments: vec![TypeNameSegment::Identifier("vector".to_string())],
                    is_global: false,
                },
                arguments: vec![TypeArgument::Type(TypeExpr::Builtin("float".to_string()))],
            },
        )],
    ));
}

#[test]
fn structured_literal_arguments_validate_for_both_callable_kinds() {
    let tag = |raw_text: &str, segments: &[&str], value: &str| TypeDescription {
        raw_text: raw_text.to_string(),
        expression: Some(TypeExpr::Template {
            name: QualifiedTypeName {
                segments: segments.iter().map(|segment| (*segment).into()).collect(),
                is_global: false,
            },
            arguments: vec![TypeArgument::Value(value.to_string())],
        }),
    };
    let design = tag("Tag<'a'>", &["Tag"], "'a'");
    let matching = tag("ns::Tag<'a'>", &["ns", "Tag"], "'a'");

    let mut design_method = method_with_parameter_types("run", &[]);
    design_method.parameters = vec![FunctionArgument {
        name: "value".to_string(),
        param_type: Some(design),
        ..Default::default()
    }];
    let mut implementation_method = design_method.clone();
    implementation_method.parameters[0].param_type = Some(matching);
    for result in validate_callable_pair(vec![design_method], vec![implementation_method]) {
        assert!(result.is_empty(), "{:?}", result.failures);
    }
}

#[test]
fn rooted_type_diagnostics_preserve_template_root_markers() {
    let rooted_payload = TypeExpr::NamedType(QualifiedTypeName {
        segments: vec!["Payload".into()],
        is_global: true,
    });
    let nested = |element| TypeExpr::Template {
        name: QualifiedTypeName {
            segments: vec!["Box".into()],
            is_global: false,
        },
        arguments: vec![TypeArgument::Type(TypeExpr::Pointer(Box::new(element)))],
    };
    let design = TypeDescription {
        raw_text: "Box<.Payload*>".to_string(),
        expression: Some(nested(rooted_payload)),
    };
    let implementation = TypeDescription {
        raw_text: "Box<Payload*>".to_string(),
        expression: Some(nested(named_type(&["vehicle", "Payload"]))),
    };
    let differences = parameter_field_differences(
        &[FunctionArgument {
            name: "data".to_string(),
            param_type: Some(design),
            ..Default::default()
        }],
        &[FunctionArgument {
            name: "data".to_string(),
            param_type: Some(implementation),
            ..Default::default()
        }],
    );
    assert_eq!(differences.len(), 1);
    assert_eq!(differences[0].design, "data: Box<.Payload*>");
    assert_eq!(differences[0].implementation, "data: Box<Payload*>");
}

#[test]
fn exact_signatures_precede_suffix_candidates_and_ambiguous_suffixes_fail() {
    let reference = |segments: &[&str]| TypeExpr::Reference(Box::new(named_type(segments)));
    let build_method = |raw_text: &str, expression: TypeExpr| {
        let mut method = method_with_parameter_types("run", &[raw_text]);
        method.parameters[0].param_type = Some(TypeDescription {
            raw_text: raw_text.to_string(),
            expression: Some(expression),
        });
        method
    };
    let design = build_method("storage::Payload&", reference(&["storage", "Payload"]));
    let exact = build_method("storage::Payload&", reference(&["storage", "Payload"]));
    let suffix = build_method(
        "vehicle::storage::Payload&",
        reference(&["vehicle", "storage", "Payload"]),
    );
    let (candidates, used_suffix) = preferred_parameter_candidate_graph(
        &[&design],
        &[&exact, &suffix],
        |design, implementation| {
            parameter_types_match_exact(&design.parameters, &implementation.parameters)
        },
        |design, implementation| {
            parameter_types_match(&design.parameters, &implementation.parameters)
        },
    );
    assert_eq!(candidates, vec![vec![0]]);
    assert_eq!(used_suffix, vec![false]);

    let left = build_method(
        "vehicle::storage::Payload&",
        reference(&["vehicle", "storage", "Payload"]),
    );
    let right = build_method(
        "vehicle::transport::Payload&",
        reference(&["vehicle", "transport", "Payload"]),
    );
    let short_design = build_method("Payload&", reference(&["Payload"]));
    let (candidates, used_suffix) = preferred_parameter_candidate_graph(
        &[&short_design],
        &[&left, &right],
        |design, implementation| {
            parameter_types_match_exact(&design.parameters, &implementation.parameters)
        },
        |design, implementation| {
            parameter_types_match(&design.parameters, &implementation.parameters)
        },
    );
    assert_eq!(candidates, vec![vec![0, 1]]);
    assert_eq!(used_suffix, vec![true]);
    assert!(matches!(
        callable_covering_matching(
            &[&short_design],
            &[&left, &right],
            &candidates,
            |_, _| true,
            &used_suffix,
        ),
        Err(OverloadMatchingFailure::AmbiguousStructuralSuffix),
    ));
    assert_eq!(
        callable_covering_matching(
            &[&short_design],
            &[&left, &right],
            &candidates,
            |_, _| false,
            &used_suffix,
        ),
        Err(OverloadMatchingFailure::NoFieldConsistentSolution),
    );
}

#[test]
fn parameter_type_normalization_ignores_top_level_const() {
    // Top-level const on a by-value parameter is not part of the signature.
    for (type_name, expected) in [
        ("void* const", "void*"),
        ("void *const", "void*"),
        ("void*const", "void*"),
        ("int* const", "int*"),
        ("const int", "int"),
        ("const std::vector<int>", "vector<int>"),
        ("const std::vector<int*>", "vector<int*>"),
        ("const std::function<void(int&)>", "function<void(int&)>"),
    ] {
        assert_eq!(
            normalize_parameter_type(type_name),
            expected,
            "type_name: {type_name:?}",
        );
    }
}

#[test]
fn parameter_type_normalization_preserves_low_level_const() {
    // Const that qualifies the pointee/referent is significant and kept.
    for (type_name, expected) in [
        ("const int*", "const int*"),
        ("const void*", "const void*"),
        ("const int&", "const int&"),
        ("const int* const", "const int*"),
        ("const int[]", "const int[]"),
        ("const char[8]", "const char[8]"),
        ("int* const*", "int*const*"),
        ("int* const&", "int*const&"),
    ] {
        assert_eq!(
            normalize_parameter_type(type_name),
            expected,
            "type_name: {type_name:?}",
        );
    }
}

#[test]
fn parameter_type_normalization_keeps_const_within_identifiers() {
    for type_name in ["Constant", "WidgetConst", "const_iterator"] {
        assert_eq!(
            normalize_parameter_type(type_name),
            normalize_type_name(type_name),
            "type_name: {type_name:?}",
        );
    }
}

#[test]
fn non_type_whitespace_normalization_collapses_whitespace() {
    for (type_name, expected) in [
        ("unsigned  long", "unsigned long"),
        (" \tunsigned\t  long  ", "unsigned long"),
        ("unsigned\t long   *", "unsigned long*"),
        ("const\t Widget   &", "const Widget&"),
    ] {
        assert_eq!(
            normalize_non_type_template_parameter_type(type_name),
            expected,
            "type_name: {type_name:?}",
        );
    }
}

#[test]
fn non_type_whitespace_normalization_preserves_literal_behavior() {
    for type_name in [
        "Tag<\"a  b\">",
        "Tag<' '>",
        "Tag<R\"delim(a  b)delim\">",
        "Tag<\"a * b\">",
    ] {
        assert_eq!(
            normalize_non_type_template_parameter_type(type_name),
            // Literal-bearing expressions retain their exact recorded spelling.
            type_name,
        );
    }
    assert_ne!(
        normalize_non_type_template_parameter_type("Tag<\"a  b\">"),
        normalize_non_type_template_parameter_type("Tag<\"a b\">"),
    );
}

#[test]
fn type_name_normalization_ignores_pointer_and_reference_spacing() {
    assert_eq!(normalize_type_name("std::uint8_t *"), "uint8_t*");
    assert_eq!(
        normalize_type_name("vehicle.Payload &"),
        "vehicle::Payload&"
    );
}

#[test]
fn type_name_normalization_strips_leading_global_namespace() {
    assert_eq!(normalize_type_name("::std::uint8_t"), "uint8_t");
    assert_eq!(
        normalize_type_name(" ::vehicle::Payload "),
        "vehicle::Payload"
    );
}

#[test]
fn class_implementation_validation_passes_when_design_class_and_methods_exist() {
    let design = index(vec![entity("Sample", vec!["run"])]);
    let implementation = index(vec![entity("sample", vec!["run", "helper"])]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(
        result.is_empty(),
        "Expected pass, got: {:?}",
        result.failures
    );
}

#[test]
fn missing_member_from_another_design_file_reports_its_own_location() {
    let mut overview = entity("Sample", vec!["run"]);
    overview.source_location = SourceLocation::new("overview.puml", 3);
    overview.methods[0].source_location = SourceLocation::new("overview.puml", 4);
    let mut detail = entity("Sample", vec!["stop"]);
    detail.source_location = SourceLocation::new("detail.puml", 10);
    detail.methods[0].source_location = SourceLocation::new("detail.puml", 11);
    let design = index(vec![overview, detail]);
    let implementation = index(vec![entity("Sample", vec!["run"])]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert_eq!(result.failures.len(), 1);
    let failure = &result.failures[0];
    assert!(failure.contains("detail.puml"), "{failure}");
    assert!(failure.contains("Design source line : 11"), "{failure}");
}

#[test]
fn class_implementation_validation_reports_missing_class() {
    let design = index(vec![entity("Sample", vec!["run"])]);
    let implementation = index(vec![]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(result.failures.iter().any(|message| message.contains(
        "[Class] Class \"Sample\" from the unit design not found in the C++ class implementation."
    )));
}

#[test]
fn class_implementation_validation_reports_missing_method() {
    let design = index(vec![entity("Sample", vec!["run"])]);
    let implementation = index(vec![entity("Sample", vec!["init"])]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(result
        .failures
        .iter()
        .any(|message| message.contains("[Member] Method \"run()\" from entity \"Sample\" in the unit design not found in the C++ class implementation.")));
}

#[test]
fn primary_template_is_filtered_only_with_matching_partial_specializations() {
    for (primary_parameters_match, include_partials, expected_failures) in
        [(false, true, 0), (true, true, 1), (false, false, 2)]
    {
        let mut design_entity = entity("amp.move_only_function", vec!["empty"]);
        design_entity.template_parameters = Some(vec![TemplateParameter::Type {
            name: "ReturnType".to_string(),
            default_type: None,
            is_pack: false,
        }]);
        let primary = SimpleEntity {
            template_kind: ClassTemplateKind::Primary,
            template_parameters: Some(vec![TemplateParameter::Type {
                default_type: None,
                name: if primary_parameters_match {
                    "ReturnType"
                } else {
                    "Signature"
                }
                .to_string(),
                is_pack: false,
            }]),
            ..entity("amp::move_only_function", vec![])
        };
        let mut entities = vec![primary];
        if include_partials {
            entities.extend([
                SimpleEntity {
                    template_kind: ClassTemplateKind::PartialSpecialization,
                    ..entity(
                        "amp::move_only_function<R(Args...), Capacity, Alignment>",
                        vec!["empty"],
                    )
                },
                SimpleEntity {
                    template_kind: ClassTemplateKind::PartialSpecialization,
                    ..entity(
                        "amp::move_only_function<R (*)(Args...), Capacity, Alignment>",
                        vec!["empty"],
                    )
                },
            ]);
        }

        let result =
            validate_class_design_implementation(&index(vec![design_entity]), &index(entities));

        assert_eq!(
            result.failures.len(),
            expected_failures,
            "{:?}",
            result.failures,
        );
        if expected_failures > 0 {
            assert!(result
                .failures
                .iter()
                .any(|message| { message.contains("Method \"empty()\"") }));
        }
        assert_eq!(
            result
                .failures
                .iter()
                .any(|message| { message.contains("template_parameters") }),
            !primary_parameters_match && !include_partials,
        );
    }
}

#[test]
fn specializations_match_base_id_and_skip_class_template_parameters() {
    let mut design_entity = entity("demo.Box", vec!["run"]);
    design_entity.template_parameters = Some(vec![TemplateParameter::Type {
        name: "T".to_string(),
        default_type: None,
        is_pack: false,
    }]);
    let design = index(vec![design_entity]);
    for (template_kind, id) in [
        (ClassTemplateKind::PartialSpecialization, "demo::Box<T*>"),
        (ClassTemplateKind::ExplicitSpecialization, "demo::Box<int>"),
    ] {
        let implementation = index(vec![SimpleEntity {
            template_kind,
            ..entity(id, vec!["run"])
        }]);
        let result = validate_class_design_implementation(&design, &implementation);
        assert!(
            result.is_empty(),
            "{template_kind:?}: {:?}",
            result.failures
        );
    }
}

#[test]
fn class_implementation_validation_reports_full_signature_for_missing_free_function_overloads() {
    let design = index_with_free_functions(vec![
        free_function("Select", &["int"]),
        free_function("Select", &["int", "int"]),
    ]);
    let implementation = index_with_free_functions(Vec::new());

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(result
        .failures
        .iter()
        .any(|message| message.contains("Free function \"Select(int)\"")));
    assert!(result
        .failures
        .iter()
        .any(|message| message.contains("Free function \"Select(int, int)\"")));
}

#[test]
fn class_implementation_validation_normalizes_nested_namespace_in_free_function_mismatch() {
    let mut design_function = free_function("Dispatch", &["int"]);
    design_function.enclosing_namespace_id = Some("vehicle.core".to_string());
    let mut implementation_function = free_function("Dispatch", &["int"]);
    implementation_function.enclosing_namespace_id = Some("vehicle::core".to_string());
    implementation_function.return_type = Some("bool".into());

    let design = index_with_free_functions(vec![design_function]);
    let implementation = index_with_free_functions(vec![implementation_function]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(result.failures.iter().any(|message| {
        message.contains("free function \"vehicle::core::Dispatch\"")
            && !message.contains("vehicle.core::Dispatch")
    }));
}

#[test]
fn class_implementation_validation_ignores_std_prefix_for_method_return_type() {
    let mut design_entity = entity("Sample", vec![]);
    design_entity.methods = vec![method_with_return_type("GetNumber", "uint8_t")];
    let mut implementation_entity = entity("Sample", vec![]);
    implementation_entity.methods = vec![method_with_return_type("GetNumber", "std::uint8_t")];

    let design = index(vec![design_entity]);
    let implementation = index(vec![implementation_entity]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(
        result.is_empty(),
        "Expected pass, got: {:?}",
        result.failures
    );
}

fn resolved(raw_text: &str, segments: &[&str]) -> TypeDescription {
    TypeDescription {
        raw_text: raw_text.to_string(),
        expression: Some(TypeExpr::NamedType(QualifiedTypeName {
            segments: segments.iter().map(|&segment| segment.into()).collect(),
            is_global: false,
        })),
    }
}

fn resolved_validation(design_type: &str) -> ValidationResult {
    let mut design_entity = entity("ns.Sample", vec![]);
    let mut design_method =
        method_with_parameter_types("Apply", &[&format!("const {design_type}&")]);
    design_method.return_type = Some(design_type.into());
    design_entity.methods = vec![design_method];

    let mut implementation_entity = entity("ns.Sample", vec![]);
    let mut implementation_method = method_with_parameter_types("Apply", &["const Result&"]);
    implementation_method.return_type = Some(resolved("Result", &["ns", "Result"]));
    implementation_method.parameters[0].param_type = Some(TypeDescription {
        raw_text: "const Result&".to_string(),
        expression: Some(TypeExpr::Reference(Box::new(TypeExpr::Const(Box::new(
            resolved("Result", &["ns", "Result"]).expression.unwrap(),
        ))))),
    });
    implementation_entity.methods = vec![implementation_method];

    validate_class_design_implementation(
        &index(vec![design_entity]),
        &index(vec![implementation_entity]),
    )
}

#[test]
#[ignore = "resolved qualified-name matching is disabled"]
fn class_implementation_validation_matches_resolved_qualified_type() {
    let result = resolved_validation("ns::Result");

    assert!(
        result.is_empty(),
        "Expected pass, got: {:?}",
        result.failures
    );
}

#[test]
fn class_implementation_validation_reports_other_qualified_type() {
    let result = resolved_validation("other::Result");

    assert!(!result.is_empty(), "Expected mismatch for other::Result");
}

#[test]
fn class_implementation_validation_reports_variable_mismatch() {
    let mut design_entity = entity("Sample", vec![]);
    design_entity.variables = vec![variable("value_", "uint8_t")];
    let mut implementation_entity = entity("Sample", vec![]);
    implementation_entity.variables = vec![variable("value_", "uint16_t")];

    let design = index(vec![design_entity]);
    let implementation = index(vec![implementation_entity]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(result.failures.iter().any(|message| {
        message.contains("[Implementation] Field variable \"value_\" data type on entity \"Sample\" differs between the unit design and the C++ class implementation.")
            && message.contains("variable \"value_\" data type")
    }));
}

#[test]
fn class_implementation_validation_reports_parameter_mismatch_for_unique_same_name_method() {
    let mut design_entity = entity("Sample", vec![]);
    design_entity.methods = vec![method_with_parameter_types("stop", &["int", "int"])];
    let mut implementation_entity = entity("Sample", vec![]);
    implementation_entity.methods = vec![method_with_parameter_types("stop", &["int", "double"])];

    let design = index(vec![design_entity]);
    let implementation = index(vec![implementation_entity]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(result.failures.iter().any(|message| {
        message.contains("method \"stop\" parameter type")
            && message.contains("int")
            && message.contains("double")
    }));
    assert!(result
        .failures
        .iter()
        .all(|message| !message.contains("[member] method")));
}

#[test]
fn class_implementation_validation_normalizes_namespace_separator_for_relationships() {
    let mut design_entity = entity("vehicle.Engine", vec![]);
    design_entity.relationships = vec![relationship(
        "vehicle.Engine",
        "vehicle.Manufacturer",
        RelationType::Composition,
    )];
    let mut implementation_entity = entity("vehicle::Engine", vec![]);
    implementation_entity.relationships = vec![relationship(
        "vehicle::Engine",
        "vehicle::Manufacturer",
        RelationType::Composition,
    )];

    let design = index(vec![design_entity]);
    let implementation = index(vec![implementation_entity]);

    let result = validate_class_design_implementation(&design, &implementation);

    assert!(
        result.is_empty(),
        "Expected pass, got: {:?}",
        result.failures
    );
}

#[test]
fn relationship_candidates_match_each_design_type_independently() {
    use RelationType::{Aggregation, Dependency};

    for design_types in [
        vec![Aggregation],
        vec![Dependency],
        vec![Aggregation, Dependency],
    ] {
        for (implementation_types, missing_dependency) in [
            (vec![Aggregation, Dependency], false),
            (vec![Dependency, Aggregation], false),
            (vec![Aggregation], true),
        ] {
            let mut design_entity = entity("vehicle.Engine", vec![]);
            design_entity.relationships = design_types
                .iter()
                .map(|kind| relationship("vehicle.Engine", "vehicle.Part", *kind))
                .collect();
            let mut implementation_entity = entity("vehicle::Engine", vec![]);
            implementation_entity.relationships = implementation_types
                .iter()
                .map(|kind| relationship("vehicle::Engine", "vehicle::Part", *kind))
                .collect();

            let result = validate_class_design_implementation(
                &index(vec![design_entity]),
                &index(vec![implementation_entity]),
            );
            let expected_failures =
                usize::from(missing_dependency && design_types.contains(&Dependency));
            assert_eq!(
                result.failures.len(),
                expected_failures,
                "design {design_types:?}, implementation {implementation_types:?}: {:?}",
                result.failures,
            );
            if expected_failures == 1 {
                let failure = &result.failures[0];
                assert!(failure.contains("[Implementation] Field \"relationship type\""));
                assert!(failure.contains("vehicle::Engine -> Dependency -> vehicle::Part"));
                assert!(!failure.contains("not found"));
            }
        }
    }
}

#[test]
fn class_implementation_validation_matches_exact_overloaded_method_signature() {
    let mut design_entity = entity("Sample", vec![]);
    design_entity.methods = vec![method_with_parameter_types("stop", &["int", "int"])];
    let mut implementation_entity = entity("Sample", vec![]);
    implementation_entity.methods = vec![
        method_with_parameter_types("stop", &["int", "double"]),
        method_with_parameter_types("stop", &["int", "int"]),
    ];

    let result = validate_class_design_implementation(
        &index(vec![design_entity]),
        &index(vec![implementation_entity]),
    );

    assert!(result.is_empty(), "{:?}", result.failures);
}

#[test]
fn class_implementation_validation_matches_unique_overloaded_method_prefix() {
    let mut design_entity = entity("Sample", vec![]);
    design_entity.methods = vec![method_with_parameter_types("stop", &["int", "int"])];
    let mut implementation_entity = entity("Sample", vec![]);
    implementation_entity.methods = vec![
        method_with_parameter_types("stop", &["int", "double"]),
        method_with_parameter_types("stop", &["int", "int", "bool"]),
    ];

    let result = validate_class_design_implementation(
        &index(vec![design_entity]),
        &index(vec![implementation_entity]),
    );

    // The old exact-arity missing-signature expectation is now a unique prefix match.
    assert!(result.is_empty(), "{:?}", result.failures);
}

#[test]
fn method_candidates_distinguish_const_overloads_in_either_order() {
    for parameter_types in [vec![], vec!["int"]] {
        for same_return_type in [true, false] {
            let mut nonconst = method_with_parameter_types("Check", &parameter_types);
            nonconst.return_type = Some("int&".into());
            let mut const_method = nonconst.clone();
            const_method.modifiers = vec![MethodModifier::Const];
            if !same_return_type {
                const_method.return_type = Some("const int&".into());
            }
            for mut implementations in [
                vec![nonconst.clone(), const_method.clone()],
                vec![const_method.clone(), nonconst.clone()],
            ] {
                // Exercise omitted trailing parameters as well as zero-parameter overloads.
                if !parameter_types.is_empty() {
                    for implementation in &mut implementations {
                        implementation.parameters.push(parameter("", "bool", false));
                    }
                }
                for designs in [
                    vec![nonconst.clone()],
                    vec![const_method.clone()],
                    vec![nonconst.clone(), const_method.clone()],
                    vec![const_method.clone(), nonconst.clone()],
                ] {
                    let mut design_entity = entity("Sample", vec![]);
                    design_entity.methods = designs;
                    let mut implementation_entity = entity("Sample", vec![]);
                    implementation_entity.methods = implementations.clone();
                    let result = validate_class_design_implementation(
                        &index(vec![design_entity]),
                        &index(vec![implementation_entity]),
                    );
                    assert!(result.is_empty(), "{:?}", result.failures);
                }
            }
        }
    }
}

#[test]
fn method_const_mismatch_reports_modifiers_in_both_directions() {
    for design_is_const in [false, true] {
        let mut design_method = method("Check");
        let mut implementation_method = method("Check");
        if design_is_const {
            design_method.modifiers.push(MethodModifier::Const);
        } else {
            implementation_method.modifiers.push(MethodModifier::Const);
        }
        let mut design_entity = entity("Sample", vec![]);
        design_entity.methods = vec![design_method];
        let mut implementation_entity = entity("Sample", vec![]);
        implementation_entity.methods = vec![implementation_method];
        let result = validate_class_design_implementation(
            &index(vec![design_entity]),
            &index(vec![implementation_entity]),
        );

        assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
        assert!(result.failures[0].contains("method \"Check\" modifiers"));
        assert!(result.failures[0].contains("[Const]"));
        assert!(result.failures[0].contains("[]"));
    }
}

#[test]
fn method_const_mismatch_does_not_select_an_unrelated_overload() {
    for design_is_const in [false, true] {
        let mut design_method = method("Check");
        let mut implementation_method = method("Check");
        if design_is_const {
            design_method.modifiers.push(MethodModifier::Const);
        } else {
            implementation_method.modifiers.push(MethodModifier::Const);
        }
        let mut design_entity = entity("Sample", vec![]);
        design_entity.methods = vec![design_method.clone()];
        let mut implementation_entity = entity("Sample", vec![]);
        implementation_entity.methods = vec![
            implementation_method,
            method_with_parameter_types("Check", &["double"]),
        ];
        let result = validate_class_design_implementation(
            &index(vec![design_entity]),
            &index(vec![implementation_entity]),
        );

        assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
        assert!(result.failures[0].contains(&format!("Method \"{}\"", method_key(&design_method))));
        assert!(result.failures[0].contains("not found"));
    }
}

/// Run the same overload matrix through both public validation paths.
fn validate_callable_pair(
    design: Vec<Method>,
    implementation: Vec<Method>,
) -> [ValidationResult; 2] {
    let as_free = |methods: &[Method]| {
        methods
            .iter()
            .map(|method| FreeFunctionDecl {
                name: method.name.clone(),
                enclosing_namespace_id: Some("vehicle::core".to_string()),
                return_type: method.return_type.clone(),
                return_multiplicity: method.return_multiplicity.clone(),
                parameters: method.parameters.clone(),
                template_parameters: method.template_parameters.clone(),
                source_location: method.source_location.clone(),
            })
            .collect()
    };
    let free_result = validate_class_design_implementation(
        &index_with_free_functions(as_free(&design)),
        &index_with_free_functions(as_free(&implementation)),
    );
    let mut design_entity = entity("Sample", vec![]);
    design_entity.methods = design;
    let mut implementation_entity = entity("Sample", vec![]);
    implementation_entity.methods = implementation;
    [
        validate_class_design_implementation(
            &index(vec![design_entity]),
            &index(vec![implementation_entity]),
        ),
        free_result,
    ]
}

#[test]
fn callable_group_matrix_is_directional_and_injective() {
    // Expected: 0 = success (including ambiguity), 2 = contention, 3 = legacy mismatch.
    let cases = vec![
        (vec![vec!["int"]], vec![vec!["int", "bool"]], 0),
        (vec![vec!["int"]], vec![vec!["int"], vec!["int", "bool"]], 0),
        (
            vec![vec!["int"], vec!["int", "bool"]],
            vec![vec!["int"], vec!["int", "bool"]],
            0,
        ),
        (
            vec![vec!["Box<int>"], vec!["Box<int>", "bool"]],
            vec![vec!["Box<int>", "bool"]],
            2,
        ),
        (
            vec![vec!["int"]],
            vec![vec!["int", "bool"], vec!["double"]],
            0,
        ),
        (
            vec![vec!["int", "int"]],
            vec![vec!["int", "double"], vec!["int", "int"]],
            0,
        ),
        (
            vec![vec!["int", "int"]],
            vec![vec!["int", "double"], vec!["int", "int", "bool"]],
            0,
        ),
        (vec![vec![]], vec![vec![], vec!["int"]], 0),
        (vec![vec![]], vec![vec!["int"]], 3),
        (vec![vec!["int", "bool"]], vec![vec!["int"]], 3),
        (
            vec![vec!["Outer<Box<int>>"]],
            vec![vec!["Outer<Box<int>, Alloc>", "bool"]],
            3,
        ),
        (
            vec![vec!["Outer<Box<int>, Alloc>"]],
            vec![vec!["Outer<Box<int>, Alloc>", "bool"]],
            0,
        ),
        (
            vec![vec!["Outer<Box<int>>"]],
            vec![vec!["Outer<Box<int, Policy>, Alloc>", "bool"]],
            3,
        ),
        (
            vec![vec!["Outer<Box<int, Policy>, Alloc>"]],
            vec![vec!["Outer<Box<int>>"]],
            3,
        ),
        (vec![vec!["Box<>"]], vec![vec!["Box<int>"]], 3),
    ];
    for (design_types, implementation_types, expected) in cases {
        let design = design_types
            .iter()
            .map(|types| method_with_parameter_types("run", types))
            .collect();
        let implementation = implementation_types
            .iter()
            .map(|types| method_with_parameter_types("run", types))
            .collect();
        for result in validate_callable_pair(design, implementation) {
            assert_eq!(
                result.is_empty(),
                expected == 0,
                "{design_types:?}, {implementation_types:?}: {:?}",
                result.failures
            );
            if expected != 0 {
                assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
                let message = &result.failures[0];
                match expected {
                    2 => assert!(
                        message
                            .to_string()
                            .to_lowercase()
                            .contains("no injective overload matching"),
                        "{message}"
                    ),
                    _ => assert!(
                        message.contains("parameter count") || message.contains("parameter type"),
                        "{message}"
                    ),
                }
            }
        }
    }
}

#[test]
fn documented_template_callable_cases_apply_to_methods_and_free_functions() {
    let type_parameter = |name: &str| TemplateParameter::Type {
        name: name.to_string(),
        default_type: None,
        is_pack: false,
    };
    let mut design = method_with_parameter_types("f", &["int"]);
    design.template_parameters = Some(vec![type_parameter("T")]);

    let mut trailing = design.clone();
    trailing.template_parameters = Some(vec![type_parameter("T"), type_parameter("U")]);
    let mut different_kind = design.clone();
    different_kind.template_parameters = Some(vec![TemplateParameter::NonType {
        name: "N".to_string(),
        value_type: "int".to_string(),
        is_pack: false,
    }]);
    let ordinary = method_with_parameter_types("f", &["int"]);
    let mut dependent_design = method_with_parameter_types("f", &["T"]);
    dependent_design.template_parameters = Some(vec![type_parameter("T")]);
    let mut renamed = method_with_parameter_types("f", &["U"]);
    renamed.template_parameters = Some(vec![type_parameter("U")]);

    let cases = vec![
        (
            "equal templates",
            design.clone(),
            vec![design.clone()],
            None,
        ),
        (
            "trailing template omission",
            design.clone(),
            vec![trailing],
            None,
        ),
        (
            "template kind mismatch",
            design.clone(),
            vec![different_kind],
            Some("template parameters"),
        ),
        (
            "missing template declaration",
            design.clone(),
            vec![ordinary.clone()],
            Some("template parameters"),
        ),
        (
            "template metadata selects a valid candidate",
            design.clone(),
            vec![ordinary, design],
            None,
        ),
        (
            "no template renaming",
            dependent_design,
            vec![renamed],
            Some("parameter type"),
        ),
    ];
    for (case, design, implementations, expected_failure) in cases {
        for result in validate_callable_pair(vec![design], implementations) {
            if let Some(expected) = expected_failure {
                let expected_count = if case == "no template renaming" { 2 } else { 1 };
                assert_eq!(
                    result.failures.len(),
                    expected_count,
                    "{case}: {:?}",
                    result.failures
                );
                assert!(
                    result
                        .failures
                        .iter()
                        .any(|message| message.to_string().to_lowercase().contains(expected)),
                    "{case}: {:?}",
                    result.failures
                );
                if case == "no template renaming" {
                    assert!(result
                        .failures
                        .iter()
                        .any(|message| message.contains("template parameters")));
                }
            } else {
                assert!(result.is_empty(), "{case}: {:?}", result.failures);
            }
        }
    }
}

#[test]
fn callable_fields_are_checked_and_can_refine_ambiguous_candidates() {
    let mut design = method_with_parameter_types("run", &["int"]);
    design.parameters[0].name = "expected".to_string();
    design.return_type = Some("Box<int>".into());
    design.template_parameters = Some(vec![TemplateParameter::Type {
        name: "T".to_string(),
        default_type: None,
        is_pack: false,
    }]);
    let mut implementation = method_with_parameter_types("run", &["int", "bool"]);
    implementation.parameters[0].name = "actual".to_string();
    implementation.return_type = Some("bool".into());
    implementation.visibility = Visibility::Private;
    implementation.modifiers = vec![MethodModifier::Static];
    for (kind, result) in validate_callable_pair(vec![design.clone()], vec![implementation.clone()])
        .into_iter()
        .enumerate()
    {
        for field in ["parameter name", "return type", "template parameters"] {
            assert!(
                result
                    .failures
                    .iter()
                    .any(|message| message.contains(field)),
                "{:?}",
                result.failures
            );
        }
        if kind == 0 {
            for field in ["visibility", "modifiers"] {
                assert!(
                    result
                        .failures
                        .iter()
                        .any(|message| message.contains(field)),
                    "{:?}",
                    result.failures
                );
            }
        }
        assert!(!result
            .failures
            .iter()
            .any(|message| message.contains("parameter count")));
    }
    // A fully consistent candidate is sufficient despite other incompatible fields.
    for result in validate_callable_pair(vec![design.clone()], vec![design, implementation]) {
        assert!(result.is_empty(), "{:?}", result.failures);
    }
}

#[test]
fn parameter_flags_are_candidate_constraints_for_both_callable_kinds() {
    for flag in [0, 1] {
        let design = method_with_parameter_types("run", &["Args"]);
        let mut mismatch = design.clone();
        if flag == 0 {
            mismatch.parameters[0].is_variadic = true;
        } else {
            mismatch.parameters[0].is_pack_expansion = true;
        }
        for result in validate_callable_pair(vec![design.clone()], vec![mismatch.clone()]) {
            assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
            assert!(result.failures[0].contains(if flag == 0 {
                "parameter variadic"
            } else {
                "parameter pack expansion"
            }));
        }
        for result in validate_callable_pair(vec![design.clone()], vec![mismatch.clone(), design]) {
            assert!(result.is_empty(), "{:?}", result.failures);
        }
    }
}

fn named_expression(name: &str) -> TypeExpr {
    TypeExpr::NamedType(class_diagram::QualifiedTypeName {
        segments: vec![name.into()],
        is_global: false,
    })
}

fn template_expression(name: &str, arguments: Vec<TypeArgument>) -> TypeExpr {
    let TypeExpr::NamedType(name) = named_expression(name) else {
        unreachable!()
    };
    TypeExpr::Template { name, arguments }
}

fn types_match(
    design: &TypeDescription,
    implementation: &TypeDescription,
    parameter: bool,
) -> bool {
    if parameter {
        optional_parameter_types_match(&Some(design.clone()), &Some(implementation.clone()))
    } else {
        type_descriptions_match(design, implementation)
    }
}

fn type_expressions_match(
    design: &TypeExpr,
    implementation: &TypeExpr,
    allow_prefix: bool,
    parameter: bool,
) -> bool {
    crate::models::type_matching::type_expressions_match(
        design,
        implementation,
        allow_prefix,
        parameter,
    )
}

fn template_type(name: &str, arguments: &[&str]) -> TypeExpr {
    template_expression(
        name,
        arguments
            .iter()
            .map(|name| TypeArgument::Type(named_expression(name)))
            .collect(),
    )
}

fn map_expression(arguments: &[&str]) -> TypeExpr {
    template_type("Map", arguments)
}

fn described(raw_text: &str, expression: TypeExpr) -> TypeDescription {
    TypeDescription {
        raw_text: raw_text.to_string(),
        expression: Some(expression),
    }
}

#[test]
fn qualified_template_segments_keep_enclosing_arguments_strict() {
    let qualified = |arguments: &[&str]| QualifiedTypeName {
        segments: vec![
            TypeNameSegment::Template {
                name: "Outer".into(),
                arguments: arguments
                    .iter()
                    .map(|name| TypeArgument::Type(named_expression(name)))
                    .collect(),
            },
            "Inner".into(),
        ],
        is_global: false,
    };
    let short = qualified(&["K"]);
    let long = qualified(&["K", "Policy"]);
    assert!(type_expressions_match(
        &TypeExpr::NamedType(short.clone()),
        &TypeExpr::NamedType(short.clone()),
        true,
        false,
    ));
    assert!(!type_expressions_match(
        &TypeExpr::NamedType(short.clone()),
        &TypeExpr::NamedType(long.clone()),
        true,
        false,
    ));
    let inner = |name, arguments: &[&str]| TypeExpr::Template {
        name,
        arguments: arguments
            .iter()
            .map(|name| TypeArgument::Type(named_expression(name)))
            .collect(),
    };
    assert!(type_expressions_match(
        &inner(short.clone(), &["V"]),
        &inner(short.clone(), &["V", "Allocator"]),
        true,
        false,
    ));
    assert!(!type_expressions_match(
        &inner(short, &["V"]),
        &inner(long, &["V", "Allocator"]),
        true,
        false,
    ));
}

fn expression_method(arguments: &[&str]) -> Method {
    let type_name = format!("Map<{}>", arguments.join(", "));
    let mut method = method_with_parameter_types("run", &[&type_name]);
    method.parameters[0].param_type = Some(described(&type_name, map_expression(arguments)));
    method.return_type = Some(described(&type_name, map_expression(arguments)));
    method
}

#[test]
fn template_expressions_allow_only_nonempty_directional_prefixes() {
    let cases: &[(&[&str], &[&str], bool)] = &[
        (&["K", "V"], &["K", "V", "Allocator"], true),
        (&["K", "V"], &["K", "V"], true),
        (&["K", "V", "Allocator"], &["K", "V"], false),
        (&["K", "V"], &["K", "Other", "Allocator"], false),
        (&[], &["K"], false),
        (&[], &[], true),
    ];
    for (design, implementation, expected) in cases {
        assert_eq!(
            type_expressions_match(
                &map_expression(design),
                &map_expression(implementation),
                true,
                false
            ),
            *expected,
            "{design:?} vs {implementation:?}"
        );
    }
    assert!(!type_expressions_match(
        &map_expression(&["K"]),
        &template_type("OtherMap", &["K", "V"]),
        true,
        false,
    ));
    assert!(!type_expressions_match(
        &template_type("::std::vehicle.Map", &["std::uint8_t"]),
        &template_type("vehicle::Map", &["uint8_t", "V"]),
        true,
        false,
    ));
}

#[test]
fn explicit_named_arguments_keep_complete_names_strict() {
    for (design, implementation, expected) in [
        ("Map<K>", "Map<K, V>", false),
        ("Outer<Map<K>>", "Outer<Map<K, V>>", false),
    ] {
        assert_eq!(
            type_expressions_match(
                &template_type("Outer", &[design]),
                &template_type("Outer", &[implementation, "Policy"]),
                true,
                false,
            ),
            expected,
            "{design} vs {implementation}",
        );
    }
}

#[test]
fn trailing_template_arguments_cannot_be_omitted_when_either_expression_is_absent() {
    let design = Some(map_expression(&["K"]));
    let implementation = Some(map_expression(&["K", "V"]));
    for (left, right) in [(&None, &None), (&design, &None), (&None, &implementation)] {
        assert!(!types_match(
            &TypeDescription {
                raw_text: "Map<K>".into(),
                expression: left.clone(),
            },
            &TypeDescription {
                raw_text: "Map<K, V>".into(),
                expression: right.clone(),
            },
            false,
        ));
    }
}

#[test]
fn trailing_template_argument_omission_keeps_explicit_value_arguments_strict() {
    let value = |text: &str| template_expression("Tag", vec![TypeArgument::Value(text.into())]);
    let prefix = described("Tag<\"std::x\">", value("\"std::x\""));
    let complete = described(
        "Tag<\"std::x\", Policy>",
        template_expression(
            "Tag",
            vec![
                TypeArgument::Value("\"std::x\"".into()),
                TypeArgument::Type(named_expression("Policy")),
            ],
        ),
    );
    assert!(types_match(&prefix, &complete, false));
    assert!(!types_match(
        &described("Tag<\"x\">", value("\"x\"")),
        &complete,
        false,
    ));
    assert!(!type_expressions_match(
        &value("K"),
        &template_type("Tag", &["K", "Policy"]),
        true,
        false
    ));
}

#[test]
fn template_arguments_cannot_be_omitted_inside_arrays_functions_or_nested_templates() {
    let short = map_expression(&["K"]);
    let long = map_expression(&["K", "V"]);
    let array = |element| TypeExpr::Array {
        element: Box::new(element),
        size: Some("3".into()),
    };
    let function = |result, parameter| TypeExpr::Function {
        return_type: Box::new(result),
        parameter_types: vec![parameter],
        is_variadic: false,
        is_noexcept: false,
    };
    let nested = |argument| template_expression("Outer", vec![TypeArgument::Type(argument)]);
    let baseline = function(short.clone(), short.clone());
    for (a, b) in [
        (array(short.clone()), array(long.clone())),
        (baseline.clone(), function(long.clone(), short.clone())),
        (baseline, function(short.clone(), long.clone())),
        (nested(short), nested(long)),
    ] {
        assert!(!types_match(
            &described("left", a),
            &described("right", b),
            false
        ));
    }
}

#[test]
fn callable_normalization_preserves_expressions_and_fallback_text() {
    let mut original = expression_method(&["K"]);
    original.return_type.as_mut().unwrap().raw_text = "std::Map<K>".into();
    original.parameters[0].param_type.as_mut().unwrap().raw_text = "std::Map<K>".into();
    let normalized = normalized_method(&original);
    assert_eq!(normalized.return_type.as_ref().unwrap().raw_text, "Map<K>");
    assert_eq!(
        normalized.return_type.as_ref().unwrap().expression,
        original.return_type.as_ref().unwrap().expression
    );
    assert_eq!(
        normalized.parameters[0]
            .param_type
            .as_ref()
            .unwrap()
            .expression,
        original.parameters[0]
            .param_type
            .as_ref()
            .unwrap()
            .expression
    );
    assert!(types_match(
        normalized.return_type.as_ref().unwrap(),
        &"Map<K>".into(),
        false
    ));
    let mut grouped_method = normalized_method(&original);
    clear_callable_expressions_for_dedup(
        &mut grouped_method.return_type,
        &mut grouped_method.parameters,
    );
    let mut function = free_function("run", &[]);
    function.return_type = original.return_type;
    function.parameters = original.parameters;
    let normalized_function = normalized_free_function(&function);
    assert_eq!(normalized_function.return_type, grouped_method.return_type);
    assert_eq!(normalized_function.parameters, grouped_method.parameters);
}

#[test]
fn ambiguous_groups_require_a_globally_field_consistent_assignment() {
    let short = method_with_parameter_types("run", &["int"]);
    let long = method_with_parameter_types("run", &["int", "bool"]);
    let longest = method_with_parameter_types("run", &["int", "bool", "float"]);
    for valid in [false, true] {
        let mut other_short = short.clone();
        other_short.return_type = Some("bool".into());
        let mut other_long = longest.clone();
        if !valid {
            other_long.return_type = Some("bool".into());
        }
        // Both designs can use `long`. With invalid other candidates, each row
        // has a fully valid edge, but the two rows cannot share that one column.
        for reverse in [false, true] {
            let mut designs = vec![short.clone(), long.clone()];
            let mut implementations = vec![other_short.clone(), long.clone(), other_long.clone()];
            if reverse {
                designs.reverse();
                implementations.reverse();
            }
            for result in validate_callable_pair(designs, implementations) {
                assert_eq!(result.is_empty(), valid, "{:?}", result.failures);
                if !valid {
                    assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
                    assert!(result.failures[0].contains("No field-consistent overload matching"));
                }
            }
        }
    }
    // Multiple fully consistent assignments are allowed, not just a single survivor.
    for result in validate_callable_pair(vec![short, long.clone()], vec![long, longest]) {
        assert!(result.is_empty(), "{:?}", result.failures);
    }
}

#[test]
fn actual_prefix_overloads_require_an_injective_assignment() {
    let short = expression_method(&["K"]);
    let long = expression_method(&["K", "V"]);
    // Both designs must survive grouping; only the long implementation can
    // serve the long design, leaving the short implementation for the short one.
    for result in validate_callable_pair(
        vec![short.clone(), long.clone()],
        vec![short.clone(), long.clone()],
    ) {
        assert!(result.is_empty(), "{:?}", result.failures);
    }
    for result in validate_callable_pair(vec![short, long.clone()], vec![long]) {
        assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
        assert!(result.failures[0]
            .to_string()
            .to_lowercase()
            .contains("no injective overload matching"));
    }
}

#[test]
fn strict_nested_actuals_reject_overload_candidates_despite_an_outer_prefix() {
    let mut design = method_with_parameter_types("run", &["Outer<Map<K>>"]);
    design.parameters[0].param_type.as_mut().unwrap().expression = Some(template_expression(
        "Outer",
        vec![TypeArgument::Type(map_expression(&["K"]))],
    ));
    let mut nested_mismatch = method_with_parameter_types("run", &["Outer<Map<K, V>, Policy>"]);
    nested_mismatch.parameters[0]
        .param_type
        .as_mut()
        .unwrap()
        .expression = Some(template_expression(
        "Outer",
        vec![
            TypeArgument::Type(map_expression(&["K", "V"])),
            TypeArgument::Type(named_expression("Policy")),
        ],
    ));
    let other = method_with_parameter_types("run", &["int"]);
    for result in validate_callable_pair(vec![design], vec![nested_mismatch, other]) {
        assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
        assert!(result.failures[0].contains("not found"));
    }
}

#[test]
fn callable_dedup_preserves_expression_presence_and_exact_expression_differences() {
    let original = expression_method(&["K"]);
    let mut no_parameter_metadata = original.clone();
    no_parameter_metadata.parameters[0]
        .param_type
        .as_mut()
        .unwrap()
        .expression = None;
    let mut no_return_metadata = original.clone();
    no_return_metadata.return_type.as_mut().unwrap().expression = None;
    let mut other_return_metadata = original.clone();
    other_return_metadata
        .return_type
        .as_mut()
        .unwrap()
        .expression = Some(map_expression(&["K", "V"]));
    let mut normalized_parameter_metadata = original.clone();
    normalized_parameter_metadata.parameters[0]
        .param_type
        .as_mut()
        .unwrap()
        .expression = Some(template_type("std::Map", &["K"]));
    for distinct in [
        no_parameter_metadata,
        no_return_metadata,
        other_return_metadata,
        normalized_parameter_metadata,
    ] {
        // Same display signature, different metadata: a valid candidate still exists.
        for result in
            validate_callable_pair(vec![original.clone()], vec![original.clone(), distinct])
        {
            assert!(result.is_empty(), "{:?}", result.failures);
        }
    }
    let mut same_at_other_location = original.clone();
    same_at_other_location.source_location = SourceLocation::new("other.hpp", 42);
    for result in validate_callable_pair(
        vec![original.clone()],
        vec![original, same_at_other_location],
    ) {
        assert!(result.is_empty(), "{:?}", result.failures);
    }
}

#[test]
fn literal_bearing_types_preserve_normalization_and_diagnostic_spelling() {
    for (design, implementation) in [
        ("Tag<\"std::a.b\">", "Tag<\"a::b\">"),
        ("Tag<'.'>", "Tag<'::'>"),
        ("Tag<R\"x(std::a.b * &)x\">", "Tag<R\"x(a::b*&)x\">"),
        ("Tag<' '>", "Tag<'\\t'>"),
        ("Tag<\"a * b\">", "Tag<\"a*b\">"),
        ("std::Tag<\"value\">", "Tag<\"value\">"),
        (" Tag<\"value\">", "Tag<\"value\">"),
        ("Tag<\"a  b\">", "Tag<\"a b\">"),
    ] {
        assert_eq!(normalize_non_type_template_parameter_type(design), design);
        assert_ne!(
            normalize_non_type_template_parameter_type(design),
            normalize_non_type_template_parameter_type(implementation)
        );
        assert_eq!(render_optional_type(&Some(design.into())), design);
        assert_eq!(render_parameter_type(&Some(design.into())), design);
    }
}

#[test]
fn literal_types_are_preserved_in_signatures_and_validation_diagnostics() {
    // Exercise every entry point with one representative raw literal;
    // spelling variations are covered by the comparison table above.
    let design = "Tag<R\"x(std::a.b * &)x\">";
    let implementation = "Tag<R\"x(a::b*&)x\">";
    let design_method = method_with_parameter_types("run", &[design]);
    assert_eq!(parameter_signature(&design_method.parameters), design);
    assert_eq!(method_key(&design_method), format!("run({design})"));
    assert_eq!(
        free_function_key(&free_function("run", &[design])),
        format!("run({design})")
    );
    for result in validate_callable_pair(
        vec![design_method.clone()],
        vec![method_with_parameter_types("run", &[implementation])],
    ) {
        let message = result
            .failures
            .iter()
            .find(|message| message.contains("parameter type"))
            .expect("literal type mismatch must be diagnosed");
        assert!(message.contains(design), "{message}");
        assert!(message.contains(implementation), "{message}");
    }
    // Overloaded missing-signature diagnostics use the same literal-safe key.
    for result in validate_callable_pair(
        vec![design_method],
        vec![
            method_with_parameter_types("run", &[implementation]),
            method_with_parameter_types("run", &["int"]),
        ],
    ) {
        assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
        assert!(
            result.failures[0].contains(&format!("run({design})")),
            "{:?}",
            result.failures
        );
    }
    for result in validate_callable_pair(
        vec![method_with_return_type("get", design)],
        vec![method_with_return_type("get", implementation)],
    ) {
        assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
        let message = &result.failures[0];
        assert!(message.contains("return type"), "{message}");
        assert!(message.contains(design), "{message}");
        assert!(message.contains(implementation), "{message}");
    }
    let mut design_entity = entity("Sample", vec![]);
    design_entity.type_aliases = vec![TypeAlias {
        alias: "Value".to_string(),
        original_type: design.into(),
        template_parameters: None,
        source_location: SourceLocation::new("design.puml", 7),
    }];
    design_entity.variables = vec![variable("value", design)];
    let mut implementation_entity = design_entity.clone();
    implementation_entity.type_aliases[0].original_type = implementation.into();
    implementation_entity.variables[0].data_type = Some(implementation.into());
    let result = validate_class_design_implementation(
        &index(vec![design_entity]),
        &index(vec![implementation_entity]),
    );
    assert_eq!(result.failures.len(), 2, "{:?}", result.failures);
    for field in ["original type", "data type"] {
        let message = result
            .failures
            .iter()
            .find(|message| message.contains(field))
            .expect("alias and variable literal mismatches must be diagnosed");
        assert!(message.contains(design), "{message}");
        assert!(message.contains(implementation), "{message}");
    }
}

#[test]
fn template_declaration_value_types_remain_strict_not_partial_arguments() {
    let value = |value_type: &str| TemplateParameter::NonType {
        name: "N".to_string(),
        value_type: value_type.to_string(),
        is_pack: false,
    };
    assert!(!template_parameters_match(
        &Some(vec![value("Box<int>")]),
        &Some(vec![value("Box<int, Policy>")])
    ));
    let nested = |value_type| TemplateParameter::Template {
        name: "C".to_string(),
        parameters: vec![value(value_type)],
        is_pack: false,
    };
    assert!(!template_parameters_match(
        &Some(vec![nested("Box<int>")]),
        &Some(vec![nested("Box<int, Policy>")])
    ));
}

#[test]
fn zero_candidate_rows_keep_missing_signature_diagnostics_for_overloaded_names() {
    for result in validate_callable_pair(
        vec![method_with_parameter_types("run", &["bool"])],
        vec![
            method_with_parameter_types("run", &["int"]),
            method_with_parameter_types("run", &["double"]),
        ],
    ) {
        assert_eq!(result.failures.len(), 1, "{:?}", result.failures);
        assert!(result.failures[0].contains("run(bool)"));
        assert!(result.failures[0].contains("not found"));
        assert!(!result.failures[0].contains("overload matching"));
    }
}

#[test]
fn group_failures_list_all_declarations_and_locations() {
    let mut design = method_with_parameter_types("run", &["int"]);
    design.source_location = SourceLocation::new("design.puml", 7);
    let mut exact = design.clone();
    exact.return_type = Some("bool".into());
    exact.source_location = SourceLocation::new("implementation.hpp", 11);
    let mut longer = exact.clone();
    longer.parameters.push(parameter("extra", "bool", false));
    longer.source_location = SourceLocation::new("implementation.hpp", 19);
    for result in validate_callable_pair(vec![design], vec![exact, longer]) {
        let message = &result.failures[0];
        for expected in [
            "run(int)",
            "extra: bool",
            "No field-consistent overload matching",
            "satisfying all field checks",
        ] {
            assert!(message.contains(expected), "{expected}: {message}");
        }
        for expected in [
            "    Source file : \"design.puml\"",
            "    Source line : 7",
            "      Source file : \"implementation.hpp\"",
            "      Source line : 11",
            "      Source line : 19",
            "Field       | Design value | Candidate value",
        ] {
            assert!(message.contains(expected), "{expected}: {message}");
        }
        for expected in [
            "\n  Reason : ",
            "\n  Design 1\n",
            "\n    Candidate 1\n",
            "\n    Candidate 2\n",
            "\n  Fix    : ",
        ] {
            assert!(message.contains(expected), "{expected}: {message}");
        }
        assert!(message.contains("\n\n"), "{message}");
        assert!(!message.contains(" -> "), "{message}");
        assert!(!message.contains("FunctionArgument"), "{message}");
        assert!(!message.contains("Some("), "{message}");
    }
}

#[test]
fn generic_group_field_conflicts_and_contention_have_distinct_guidance() {
    let first = method_with_parameter_types("run", &["int"]);
    let mut second = first.clone();
    second.return_type = Some("bool".into());
    second.source_location = SourceLocation::new("second.puml", 8);
    let mut third = first.clone();
    third.parameters.push(parameter("force", "bool", false));
    let mut conflicting = second.clone();
    conflicting.return_type = Some("double".into());
    for result in validate_callable_pair(
        vec![first.clone(), second.clone()],
        vec![first.clone(), conflicting, third],
    ) {
        let message = &result.failures[0];
        assert!(
            message.contains("Parameter-compatible candidates exist, but no one-to-one assignment satisfies all field checks."),
            "{message}"
        );
        assert!(message.contains("\n  Design 1\n"), "{message}");
        assert!(message.contains("\n    Candidate 3\n"), "{message}");
        assert!(!message.contains("Both implementation"), "{message}");
        assert!(message.contains("satisfying all field checks"), "{message}");
    }
    for result in validate_callable_pair(vec![first.clone(), second], vec![first]) {
        let message = &result.failures[0];
        assert!(
            message
                .contains("Design declarations compete for the same implementation declarations."),
            "{message}"
        );
        assert!(
            message.contains("No one-to-one matching can cover all design declarations."),
            "{message}"
        );
        assert!(
            message.contains(
                "Provide distinct matching implementation overloads or correct the design"
            ),
            "{message}"
        );
        assert!(
            !message.contains("additional overload design declarations"),
            "{message}"
        );
    }
}

#[test]
fn simple_callable_fields_preserve_raw_parameters_and_sort_without_deduplication() {
    let raw_type = "Tag<R\"tag(a  b)tag\", ' ', \"c  d\">";
    let parameters = vec![
        parameter("payload", raw_type, false),
        FunctionArgument {
            name: "args".to_string(),
            param_type: Some("Args".into()),
            is_pack_expansion: true,
            ..Default::default()
        },
        FunctionArgument {
            name: "unknown".to_string(),
            ..Default::default()
        },
        FunctionArgument {
            is_variadic: true,
            ..Default::default()
        },
    ];
    let declaration = format_function_declaration("vehicle::Sample::run", &parameters);
    assert_eq!(
        declaration,
        format!(
            "vehicle::Sample::run(payload: {raw_type}, args: Args..., unknown: <unknown>, ...)"
        )
    );
    let unknown = SourceLocation::new("", 0);
    let early = SourceLocation::new("a.hpp", 2);
    let late = SourceLocation::new("a.hpp", 10);
    let other_file = SourceLocation::new("b.hpp", 1);
    let message = format_overload_matching_failure(
        "method vehicle::Sample::run",
        &OverloadMatchingFailure::NoSolution,
        [(declaration.clone(), &unknown)].into_iter(),
        [
            ("z()".to_string(), &early),
            (declaration.clone(), &other_file),
            (declaration.clone(), &late),
            (declaration.clone(), &early),
            (declaration.clone(), &early),
        ]
        .into_iter(),
        None,
    );
    for (label, value) in [
        ("Design source file", "\"<unknown>\""),
        ("Design source line", "<unknown>"),
        ("Implementation source line 1", "2"),
        ("Implementation source line 2", "2"),
        ("Implementation source line 3", "10"),
        ("Implementation source file 4", "\"b.hpp\""),
        ("Implementation value 5", "z()"),
    ] {
        assert!(
            message.contains(&format!("\n  {label:28} : {value}")),
            "{message}"
        );
    }
    assert_eq!(
        message.to_string().matches(&declaration).count(),
        5,
        "{message}"
    );
    assert!(!message.contains("\n\n"), "{message}");
}

#[test]
fn callable_duplicates_ignore_locations_on_both_sides() {
    let design = method_with_parameter_types("run", &["int"]);
    let exact = design.clone();
    let mut distinct = exact.clone();
    distinct.source_location = SourceLocation::new("other.hpp", 9);
    for (design, implementation) in [
        (vec![design.clone()], vec![exact.clone(), distinct.clone()]),
        (vec![design.clone(), distinct.clone()], vec![exact.clone()]),
        (
            vec![design.clone(), design, distinct.clone()],
            vec![distinct, exact.clone(), exact],
        ),
    ] {
        for result in validate_callable_pair(design, implementation) {
            assert!(result.is_empty(), "{:?}", result.failures);
        }
    }
}

#[test]
fn conflicting_callable_attributes_remain_distinct_on_both_sides() {
    let exact = method_with_parameter_types("run", &["int"]);
    for field in ["return", "name", "template", "visibility", "static"] {
        let mut conflict = exact.clone();
        match field {
            "return" => conflict.return_type = Some("bool".into()),
            "name" => conflict.parameters[0].name = "different".to_string(),
            "template" => {
                conflict.template_parameters = Some(vec![TemplateParameter::Type {
                    name: "T".to_string(),
                    default_type: None,
                    is_pack: false,
                }])
            }
            "visibility" => conflict.visibility = Visibility::Private,
            _ => conflict.modifiers = vec![MethodModifier::Static],
        }
        let methods_only = matches!(field, "visibility" | "static");
        for result in
            validate_callable_pair(vec![exact.clone()], vec![exact.clone(), conflict.clone()])
        {
            assert!(result.is_empty(), "{field}: {:?}", result.failures);
        }
        for (kind, result) in
            validate_callable_pair(vec![exact.clone(), conflict], vec![exact.clone()])
                .into_iter()
                .enumerate()
        {
            if methods_only && kind == 1 {
                assert!(result.is_empty(), "{:?}", result.failures);
            } else {
                assert_eq!(result.failures.len(), 1, "{field}: {:?}", result.failures);
                assert!(result.failures[0]
                    .to_string()
                    .to_lowercase()
                    .contains("no injective overload matching"));
            }
        }
    }
}

#[test]
fn empty_candidate_rows_do_not_hide_contention_or_fail_valid_ambiguity() {
    for (design_types, implementation_types, reason) in [
        (
            vec![vec!["bool"], vec!["Box<int>"], vec!["Box<int>", "int"]],
            vec![vec!["Box<int>", "int"], vec!["double"]],
            "no injective overload matching",
        ),
        (
            vec![vec!["bool"], vec!["int"]],
            vec![vec!["int"], vec!["int", "bool"]],
            "",
        ),
    ] {
        for reverse in [false, true] {
            let mut design: Vec<_> = design_types
                .iter()
                .map(|types| method_with_parameter_types("run", types))
                .collect();
            let mut implementation: Vec<_> = implementation_types
                .iter()
                .map(|types| method_with_parameter_types("run", types))
                .collect();
            if reverse {
                design.reverse();
                implementation.reverse();
            }
            for result in validate_callable_pair(design, implementation) {
                assert_eq!(
                    result.failures.len(),
                    if reason.is_empty() { 1 } else { 2 },
                    "{:?}",
                    result.failures
                );
                assert!(result
                    .failures
                    .iter()
                    .any(|message| message.contains("not found")));
                if !reason.is_empty() {
                    assert!(result
                        .failures
                        .iter()
                        .any(|message| message.to_string().to_lowercase().contains(reason)));
                }
            }
        }
    }
}

#[test]
fn free_function_groups_use_fully_qualified_names() {
    let mut design = free_function("run", &["int"]);
    let renamed = free_function("other", &["int"]);
    assert!(!free_functions_match(&design, &renamed));
    design.enclosing_namespace_id = Some("vehicle.core".to_string());
    let mut selected = design.clone();
    selected.enclosing_namespace_id = Some("vehicle::core".to_string());
    selected.parameters.push(parameter("", "bool", false));
    let mut other = selected.clone();
    other.enclosing_namespace_id = Some("other".to_string());
    let result = validate_class_design_implementation(
        &index_with_free_functions(vec![design]),
        &index_with_free_functions(vec![selected, other]),
    );
    assert!(result.is_empty(), "{:?}", result.failures);
}

#[test]
fn class_implementation_validation_keeps_failures_and_diagnostics_separate() {
    enable_trace_diagnostics();

    let mut design_entity = entity("Sample", vec![]);
    design_entity.variables = vec![variable("value_", "uint8_t")];
    let mut implementation_entity = entity("Sample", vec![]);
    implementation_entity.variables = vec![variable("value_", "uint16_t")];

    let design = index(vec![design_entity]);
    let implementation = index(vec![implementation_entity]);

    let result = validate_class_design_implementation(&design, &implementation);
    let diagnostics = result.diagnostics.render();

    assert!(result
        .failures
        .iter()
        .any(|message| message.contains("[Implementation] Field")));
    assert!(diagnostics.contains("Comparing design entity"));
    assert!(!diagnostics.contains("[Implementation] Field"));
}
