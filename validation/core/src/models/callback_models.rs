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

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use class_diagram::{ClassDiagram, EntityType, Method, SimpleEntity, TypeDescription, Visibility};
use source_location::SourceLocation;

use super::class_diagram_models::interface_in_scope;
use super::type_names::{base_type_name, method_key, normalize_qualified_name, normalized_method};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TemplateArgumentLimit {
    Limited(usize),
    /// No limit is checked for parameter packs or incomplete declarations.
    NotLimited,
}

impl TemplateArgumentLimit {
    pub(crate) fn from_method(method: &Method) -> Self {
        match method.template_parameters.as_deref() {
            Some(parameters)
                if !parameters.is_empty() && !parameters.iter().any(|p| p.is_pack()) =>
            {
                Self::Limited(parameters.len())
            }
            _ => Self::NotLimited,
        }
    }

    pub(crate) fn accepts(self, count: Option<usize>) -> bool {
        match (self, count) {
            (Self::Limited(maximum), Some(count)) => count <= maximum,
            _ => true,
        }
    }
}

pub(crate) fn template_argument_count(arguments: &[TypeDescription]) -> Option<usize> {
    (!arguments
        .iter()
        .any(|argument| argument.raw_text.contains("...")))
    .then_some(arguments.len())
}

/// Number of arguments a callback `operator()` accepts. A variadic parameter
/// takes any number of further arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CallbackArity {
    fixed: usize,
    open_ended: bool,
}

impl CallbackArity {
    pub fn accepts(self, argument_count: usize) -> bool {
        if self.open_ended {
            argument_count >= self.fixed
        } else {
            argument_count == self.fixed
        }
    }
}

impl fmt::Display for CallbackArity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.open_ended {
            write!(formatter, "at least {}", self.fixed)
        } else {
            write!(formatter, "{}", self.fixed)
        }
    }
}

#[derive(Clone, Debug)]
struct CallbackParameter {
    interface_id: String,
    name: String,
    callback_type_id: String,
}

#[derive(Clone, Debug)]
struct ApiMethod {
    interface_id: String,
    name: String,
    parameter_types: Vec<Option<String>>,
    /// The last parameter is a variadic or pack parameter.
    variadic: bool,
    template_argument_limit: TemplateArgumentLimit,
}

impl ApiMethod {
    /// Callback type of the parameter that takes the argument at `position`
    /// when called with `argument_count` arguments. `None` when the call does
    /// not fit the method.
    fn parameter_type_at(&self, argument_count: usize, position: usize) -> Option<Option<String>> {
        let declared = self.parameter_types.len();
        if self.variadic {
            (argument_count + 1 >= declared)
                .then(|| self.parameter_types[position.min(declared - 1)].clone())
        } else {
            (argument_count <= declared && position < declared)
                .then(|| self.parameter_types[position].clone())
        }
    }
}

/// A `<<callback>>` declaration that cannot be used as a callback type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallbackDeclarationIssue {
    /// The stereotype sits on an entity that is not an interface.
    NotAnInterface(EntityType),
    /// No public `operator()`.
    MissingOperator,
    /// Several public `operator()` overloads.
    OverloadedOperator(usize),
    /// No public API method takes the interface as a parameter.
    Unused,
    /// A parameter type names several callback interfaces. `entity_id` is the
    /// public API entity that declares the method.
    AmbiguousParameterType {
        method: String,
        parameter: String,
        candidates: Vec<String>,
    },
}

#[derive(Clone, Debug)]
pub struct CallbackDeclaration {
    pub entity_id: String,
    pub issue: CallbackDeclarationIssue,
    pub source_location: SourceLocation,
}

/// Callback interfaces (`<<callback>>`) of the public API and the API
/// parameters that take them.
#[derive(Default)]
pub struct CallbackIndex {
    callbacks: BTreeMap<String, BTreeSet<CallbackArity>>,
    parameters: Vec<CallbackParameter>,
    api_methods: Vec<ApiMethod>,
    issues: Vec<CallbackDeclaration>,
}

impl CallbackIndex {
    /// Declarations of one id across the diagrams count as one interface.
    pub fn build(diagrams: &[ClassDiagram]) -> Self {
        let mut declarations: BTreeMap<&str, Vec<&SimpleEntity>> = BTreeMap::new();
        for entity in diagrams.iter().flat_map(|diagram| &diagram.entities) {
            declarations
                .entry(entity.id.as_str())
                .or_default()
                .push(entity);
        }

        let mut index = Self::default();
        let mut callback_declarations: Vec<(&str, &SimpleEntity)> = Vec::new();
        let mut api_entities: Vec<(&str, &Vec<&SimpleEntity>, bool)> = Vec::new();
        for (&id, entities) in &declarations {
            let Some(&declared) = entities
                .iter()
                .find(|entity| has_callback_stereotype(entity))
            else {
                let is_interface = entities
                    .iter()
                    .any(|entity| entity.entity_type == EntityType::Interface);
                api_entities.push((id, entities, is_interface));
                continue;
            };
            if let Some(misplaced) = entities.iter().find(|entity| {
                has_callback_stereotype(entity) && entity.entity_type != EntityType::Interface
            }) {
                index.report(
                    id,
                    misplaced,
                    CallbackDeclarationIssue::NotAnInterface(misplaced.entity_type),
                );
                continue;
            }

            let arities: Vec<CallbackArity> = unique_methods(entities)
                .into_iter()
                .filter(|method| method.name == "operator()")
                .map(|method| {
                    let variadic = method
                        .parameters
                        .iter()
                        .filter(|parameter| parameter.is_variadic || parameter.is_pack_expansion)
                        .count();
                    CallbackArity {
                        fixed: method.parameters.len() - variadic,
                        open_ended: variadic > 0,
                    }
                })
                .collect();
            match arities.len() {
                0 => index.report(id, declared, CallbackDeclarationIssue::MissingOperator),
                1 => {}
                count => index.report(
                    id,
                    declared,
                    CallbackDeclarationIssue::OverloadedOperator(count),
                ),
            }
            index
                .callbacks
                .entry(id.to_string())
                .or_default()
                .extend(arities);
            callback_declarations.push((id, declared));
        }

        let mut used_callbacks = BTreeSet::new();
        // Methods of any API entity use a callback; only interface methods
        // register callbacks for sequence checks.
        for (entity_id, entities, is_interface) in api_entities {
            for method in unique_api_methods(entities) {
                let mut parameter_types = Vec::new();
                for parameter in &method.parameters {
                    let matches = parameter
                        .param_type
                        .as_ref()
                        .map(|ty| index.matching_callback_types(&ty.raw_text))
                        .unwrap_or_default();
                    used_callbacks.extend(matches.iter().cloned());
                    if matches.len() > 1 {
                        index.report_at(
                            entity_id,
                            &method.source_location,
                            CallbackDeclarationIssue::AmbiguousParameterType {
                                method: method.name.clone(),
                                parameter: parameter.name.clone(),
                                candidates: matches.clone(),
                            },
                        );
                    }
                    parameter_types.push(match matches.as_slice() {
                        [only] => Some(only.clone()),
                        _ => None,
                    });
                }

                if !is_interface {
                    continue;
                }

                index.api_methods.push(ApiMethod {
                    interface_id: entity_id.to_string(),
                    name: method.name.clone(),
                    variadic: method.parameters.last().is_some_and(|parameter| {
                        parameter.is_variadic || parameter.is_pack_expansion
                    }),
                    parameter_types,
                    template_argument_limit: TemplateArgumentLimit::from_method(method),
                });
            }

            if is_interface {
                let mut names = BTreeSet::new();
                for parameter in entities
                    .iter()
                    .flat_map(|entity| &entity.methods)
                    .filter(|method| method.visibility == Visibility::Public)
                    .flat_map(|method| &method.parameters)
                    .filter(|parameter| !parameter.name.is_empty())
                {
                    let Some(ty) = &parameter.param_type else {
                        continue;
                    };
                    if let [callback_type_id] =
                        index.matching_callback_types(&ty.raw_text).as_slice()
                    {
                        names.insert((parameter.name.clone(), callback_type_id.clone()));
                    }
                }
                index
                    .parameters
                    .extend(
                        names
                            .into_iter()
                            .map(|(name, callback_type_id)| CallbackParameter {
                                interface_id: entity_id.to_string(),
                                name,
                                callback_type_id,
                            }),
                    );
            }
        }

        for (id, declared) in callback_declarations {
            if !used_callbacks.contains(id) {
                index.report(id, declared, CallbackDeclarationIssue::Unused);
            }
        }

        index
    }

    fn report(&mut self, id: &str, entity: &SimpleEntity, issue: CallbackDeclarationIssue) {
        self.report_at(id, &entity.source_location, issue);
    }

    fn report_at(
        &mut self,
        id: &str,
        source_location: &SourceLocation,
        issue: CallbackDeclarationIssue,
    ) {
        self.issues.push(CallbackDeclaration {
            entity_id: id.to_string(),
            issue,
            source_location: source_location.clone(),
        });
    }

    /// Callback declarations that cannot be used as callback types.
    pub fn declaration_issues(&self) -> &[CallbackDeclaration] {
        &self.issues
    }

    /// Callback interfaces a written type names. A qualified spelling matches
    /// the trailing segments of the interface id.
    fn matching_callback_types(&self, raw_type: &str) -> Vec<String> {
        let written = base_type_name(raw_type);
        let suffix = format!("::{written}");
        self.callbacks
            .keys()
            .filter(|id| {
                let id = normalize_qualified_name(id);
                id == written || id.ends_with(&suffix)
            })
            .cloned()
            .collect()
    }

    /// Callback types of the API parameters named `parameter_name`, restricted
    /// to the given scopes (empty means the whole public API).
    pub fn callback_types_named_by(
        &self,
        parameter_name: &str,
        provided_interfaces: &BTreeSet<String>,
        required_interfaces: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        self.parameters
            .iter()
            .filter(|parameter| parameter.name == parameter_name)
            .filter(|parameter| interface_in_scope(provided_interfaces, &parameter.interface_id))
            .filter(|parameter| {
                interface_in_scope(required_interfaces, &parameter.callback_type_id)
            })
            .map(|parameter| parameter.callback_type_id.clone())
            .collect()
    }

    pub fn callback_arities(&self, callback_type_id: &str) -> Option<&BTreeSet<CallbackArity>> {
        self.callbacks
            .get(callback_type_id)
            .filter(|arities| !arities.is_empty())
    }

    /// Callback type of the parameter at `parameter_position` of the API
    /// method `method_name` called with `argument_count` arguments, when all
    /// matching overloads agree.
    pub fn registration_callback_type(
        &self,
        provided_interfaces: &BTreeSet<String>,
        method_name: &str,
        argument_count: usize,
        parameter_position: usize,
    ) -> Option<String> {
        self.registration_callback_type_for_templates(
            provided_interfaces,
            method_name,
            argument_count,
            parameter_position,
            None,
        )
    }

    pub(crate) fn registration_callback_type_for_templates(
        &self,
        provided_interfaces: &BTreeSet<String>,
        method_name: &str,
        argument_count: usize,
        parameter_position: usize,
        template_count: Option<usize>,
    ) -> Option<String> {
        let candidates = self.registration_candidates(
            provided_interfaces,
            method_name,
            argument_count,
            parameter_position,
            template_count,
        );
        (candidates.len() == 1)
            .then(|| candidates.into_iter().next().flatten())
            .flatten()
    }

    /// True when the API method exists but no matching overload takes a
    /// callback at `parameter_position`.
    pub fn lacks_callback_parameter(
        &self,
        provided_interfaces: &BTreeSet<String>,
        method_name: &str,
        argument_count: usize,
        parameter_position: usize,
    ) -> bool {
        self.lacks_callback_parameter_for_templates(
            provided_interfaces,
            method_name,
            argument_count,
            parameter_position,
            None,
        )
    }

    pub(crate) fn lacks_callback_parameter_for_templates(
        &self,
        provided_interfaces: &BTreeSet<String>,
        method_name: &str,
        argument_count: usize,
        parameter_position: usize,
        template_count: Option<usize>,
    ) -> bool {
        let candidates = self.registration_candidates(
            provided_interfaces,
            method_name,
            argument_count,
            parameter_position,
            template_count,
        );
        !candidates.is_empty() && candidates.iter().all(Option::is_none)
    }

    fn registration_candidates(
        &self,
        provided_interfaces: &BTreeSet<String>,
        method_name: &str,
        argument_count: usize,
        parameter_position: usize,
        template_count: Option<usize>,
    ) -> BTreeSet<Option<String>> {
        self.api_methods
            .iter()
            .filter(|method| method.name == method_name)
            .filter(|method| interface_in_scope(provided_interfaces, &method.interface_id))
            .filter(|method| method.template_argument_limit.accepts(template_count))
            .filter_map(|method| method.parameter_type_at(argument_count, parameter_position))
            .collect()
    }
}

fn unique_api_methods<'a>(entities: &[&'a SimpleEntity]) -> Vec<&'a Method> {
    let mut seen = BTreeSet::new();
    entities
        .iter()
        .flat_map(|entity| &entity.methods)
        .filter(|method| method.visibility == Visibility::Public)
        .filter(|method| {
            seen.insert((
                method_key(&normalized_method(method)),
                TemplateArgumentLimit::from_method(method),
            ))
        })
        .collect()
}

/// The public methods of the declarations, each overload once.
fn unique_methods<'a>(entities: &[&'a SimpleEntity]) -> Vec<&'a Method> {
    let mut seen = BTreeSet::new();
    entities
        .iter()
        .flat_map(|entity| &entity.methods)
        .filter(|method| method.visibility == Visibility::Public)
        .filter(|method| seen.insert(method_key(&normalized_method(method))))
        .collect()
}

fn has_callback_stereotype(entity: &SimpleEntity) -> bool {
    entity
        .stereotypes
        .iter()
        .any(|stereotype| stereotype.eq_ignore_ascii_case("callback"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use class_diagram::{
        ClassDiagram, ClassTemplateKind, FunctionArgument, Method, MethodModifier, SimpleEntity,
        TypeDescription, Visibility,
    };

    fn interface(name: &str, namespace: Option<&str>) -> SimpleEntity {
        SimpleEntity {
            id: namespace.map_or_else(
                || name.to_string(),
                |namespace| format!("{namespace}.{name}"),
            ),
            name: name.to_string(),
            enclosing_namespace_id: namespace.map(str::to_string),
            stereotypes: Vec::new(),
            entity_type: EntityType::Interface,
            template_kind: ClassTemplateKind::NonTemplate,
            type_aliases: Vec::new(),
            variables: Vec::new(),
            methods: Vec::new(),
            template_parameters: None,
            enum_literals: Vec::new(),
            relationships: Vec::new(),
            source_location: Default::default(),
        }
    }

    fn method(name: &str) -> Method {
        Method {
            name: name.to_string(),
            is_conversion: false,
            return_type: None,
            return_multiplicity: None,
            visibility: Visibility::Public,
            parameters: Vec::new(),
            template_parameters: None,
            modifiers: Vec::<MethodModifier>::new(),
            source_location: Default::default(),
        }
    }

    fn callback_index() -> CallbackIndex {
        let mut callback = interface("Callback", None);
        callback.stereotypes.push("CALLBACK".to_string());
        let mut operator = method("operator()");
        operator.parameters.push(FunctionArgument {
            name: "message".to_string(),
            param_type: Some(TypeDescription::from("Message")),
            direction: None,
            multiplicity: None,
            is_variadic: false,
            is_pack_expansion: false,
        });
        callback.methods.push(operator);

        let mut service = interface("Service", None);
        let mut register = method("Register");
        register.parameters.push(FunctionArgument {
            name: "on_message".to_string(),
            param_type: Some(TypeDescription::from("Callback")),
            direction: None,
            multiplicity: None,
            is_variadic: false,
            is_pack_expansion: false,
        });
        service.methods.push(register);

        CallbackIndex::build(&[ClassDiagram {
            name: "api".to_string(),
            entities: vec![callback, service],
            ..ClassDiagram::default()
        }])
    }

    #[test]
    fn indexes_callback_operator_arity_and_public_api_parameter() {
        let index = callback_index();

        assert_eq!(
            index.callback_arities("Callback"),
            Some(&BTreeSet::from([CallbackArity {
                fixed: 1,
                open_ended: false
            }]))
        );
        assert_eq!(
            index.callback_types_named_by(
                "on_message",
                &BTreeSet::from(["Service".to_string()]),
                &BTreeSet::from(["Callback".to_string()]),
            ),
            BTreeSet::from(["Callback".to_string()])
        );
        assert_eq!(
            index.registration_callback_type(
                &BTreeSet::from(["Service".to_string()]),
                "Register",
                1,
                0
            ),
            Some("Callback".to_string())
        );
    }

    #[test]
    fn ambiguous_callback_type_leaf_does_not_resolve() {
        let mut callback_a = interface("Callback", Some("a"));
        callback_a.stereotypes.push("callback".to_string());
        let mut callback_b = interface("Callback", Some("b"));
        callback_b.stereotypes.push("callback".to_string());
        let mut service = interface("Service", None);
        let mut register = method("Register");
        register.parameters.push(FunctionArgument {
            name: "handler".to_string(),
            param_type: Some(TypeDescription::from("Callback")),
            direction: None,
            multiplicity: None,
            is_variadic: false,
            is_pack_expansion: false,
        });
        service.methods.push(register);

        let index = CallbackIndex::build(&[ClassDiagram {
            name: "api".to_string(),
            entities: vec![callback_a, callback_b, service],
            ..ClassDiagram::default()
        }]);

        assert!(index
            .callback_types_named_by("handler", &BTreeSet::new(), &BTreeSet::new())
            .is_empty());
    }

    #[test]
    fn same_parameter_name_within_required_callback_scope_is_ambiguous() {
        let mut callback = interface("Callback", None);
        callback.stereotypes.push("callback".to_string());
        let mut other_callback = interface("OtherCallback", None);
        other_callback.stereotypes.push("callback".to_string());

        let mut service = interface("Service", None);
        let mut first = method("RegisterFirst");
        first.parameters.push(FunctionArgument {
            name: "handler".to_string(),
            param_type: Some(TypeDescription::from("Callback")),
            direction: None,
            multiplicity: None,
            is_variadic: false,
            is_pack_expansion: false,
        });
        let mut second = method("RegisterSecond");
        second.parameters.push(FunctionArgument {
            name: "handler".to_string(),
            param_type: Some(TypeDescription::from("OtherCallback")),
            direction: None,
            multiplicity: None,
            is_variadic: false,
            is_pack_expansion: false,
        });
        service.methods.extend([first, second]);

        let index = CallbackIndex::build(&[ClassDiagram {
            name: "api".to_string(),
            entities: vec![callback, other_callback, service],
            ..ClassDiagram::default()
        }]);

        assert_eq!(
            index.callback_types_named_by(
                "handler",
                &BTreeSet::from(["Service".to_string()]),
                &BTreeSet::from(["Callback".to_string(), "OtherCallback".to_string()])
            ),
            BTreeSet::from(["Callback".to_string(), "OtherCallback".to_string()])
        );
    }

    fn parameter(name: &str, type_name: &str) -> FunctionArgument {
        FunctionArgument {
            name: name.to_string(),
            param_type: Some(TypeDescription::from(type_name)),
            direction: None,
            multiplicity: None,
            is_variadic: false,
            is_pack_expansion: false,
        }
    }

    #[test]
    fn duplicate_api_declarations_across_diagrams_keep_public_parameter_names() {
        let mut first = interface("Service", None);
        let mut register = method("Register");
        register.parameters.push(parameter("handler", "Callback"));
        first.methods.push(register.clone());

        let mut second = interface("Service", None);
        let mut private = register.clone();
        private.visibility = Visibility::Private;
        private.parameters[0].name = "private_handler".to_string();
        second.methods.push(private);
        register.parameters[0].name = "listener".to_string();
        second.methods.push(register.clone());
        second.methods.push(register.clone());
        register.parameters[0].name.clear();
        second.methods.push(register);

        for diagrams in [
            vec![first.clone(), second.clone()],
            vec![second.clone(), first.clone()],
        ] {
            let index = CallbackIndex::build(&[
                ClassDiagram {
                    entities: vec![operator_callback("Callback"), diagrams[0].clone()],
                    ..ClassDiagram::default()
                },
                ClassDiagram {
                    entities: vec![diagrams[1].clone()],
                    ..ClassDiagram::default()
                },
            ]);
            for name in ["handler", "listener"] {
                assert_eq!(
                    index.callback_types_named_by(name, &BTreeSet::new(), &BTreeSet::new()),
                    BTreeSet::from(["Callback".to_string()])
                );
            }
            for name in ["", "private_handler"] {
                assert!(index
                    .callback_types_named_by(name, &BTreeSet::new(), &BTreeSet::new())
                    .is_empty());
            }
            assert_eq!(index.parameters.len(), 2);
            assert_eq!(index.api_methods.len(), 1);
            assert_eq!(
                index.registration_callback_type(&BTreeSet::new(), "Register", 1, 0),
                Some("Callback".to_string())
            );
            assert!(index.declaration_issues().is_empty());
        }
    }

    #[test]
    fn public_callback_operator_is_kept_regardless_of_visibility_order() {
        let public = method("operator()");
        let mut private = public.clone();
        private.visibility = Visibility::Private;
        for methods in [
            vec![private.clone(), public.clone()],
            vec![public.clone(), private.clone()],
        ] {
            let mut callback = callback("Callback", None);
            callback.methods = methods;
            let issues = declaration_issues(vec![callback, api_taking("Callback")]);
            assert!(issues.is_empty(), "{issues:?}");
        }
    }

    fn index_with_registration(
        callbacks: Vec<SimpleEntity>,
        parameter_type: &str,
    ) -> CallbackIndex {
        let mut service = interface("Service", None);
        let mut register = method("Register");
        register
            .parameters
            .push(parameter("handler", parameter_type));
        service.methods.push(register);
        let mut entities = callbacks;
        entities.push(service);
        CallbackIndex::build(&[ClassDiagram {
            name: "api".to_string(),
            entities,
            ..ClassDiagram::default()
        }])
    }

    fn callback(name: &str, namespace: Option<&str>) -> SimpleEntity {
        let mut callback = interface(name, namespace);
        callback.stereotypes.push("callback".to_string());
        callback
    }

    fn handler_types(index: &CallbackIndex) -> BTreeSet<String> {
        index.callback_types_named_by("handler", &BTreeSet::new(), &BTreeSet::new())
    }

    #[test]
    fn parameter_types_with_cv_qualifiers_and_references_resolve() {
        for written in [
            "const Callback&",
            "Callback const&",
            "Callback* const",
            "volatile Callback &&",
        ] {
            let index = index_with_registration(vec![callback("Callback", None)], written);
            assert_eq!(
                handler_types(&index),
                BTreeSet::from(["Callback".to_string()]),
                "{written}"
            );
        }
    }

    #[test]
    fn qualified_parameter_type_selects_among_same_named_callbacks() {
        let callbacks = vec![
            callback("Callback", Some("a")),
            callback("Callback", Some("b")),
        ];

        let qualified = index_with_registration(callbacks.clone(), "b::Callback");
        assert_eq!(
            handler_types(&qualified),
            BTreeSet::from(["b.Callback".to_string()])
        );

        let unqualified = index_with_registration(callbacks, "Callback");
        assert!(handler_types(&unqualified).is_empty());
    }

    #[test]
    fn variadic_operator_accepts_open_ended_argument_counts() {
        let mut variadic = callback("Callback", None);
        let mut operator = method("operator()");
        let mut rest = parameter("rest", "Args");
        rest.is_pack_expansion = true;
        operator.parameters = vec![parameter("first", "int"), rest];
        variadic.methods.push(operator);

        let index = index_with_registration(vec![variadic], "Callback");
        let arity = *index
            .callback_arities("Callback")
            .and_then(|arities| arities.iter().next())
            .expect("arity");

        assert!(!arity.accepts(0));
        assert!(arity.accepts(1));
        assert!(arity.accepts(4));
        assert_eq!(arity.to_string(), "at least 1");
    }

    fn declaration_issues(entities: Vec<SimpleEntity>) -> Vec<CallbackDeclarationIssue> {
        CallbackIndex::build(&[ClassDiagram {
            name: "api".to_string(),
            entities,
            ..ClassDiagram::default()
        }])
        .declaration_issues()
        .iter()
        .map(|declaration| declaration.issue.clone())
        .collect()
    }

    fn operator_callback(name: &str) -> SimpleEntity {
        let mut entity = callback(name, None);
        entity.methods.push(method("operator()"));
        entity
    }

    fn api_taking(callback_type: &str) -> SimpleEntity {
        let mut service = interface("Service", None);
        let mut register = method("Register");
        register
            .parameters
            .push(parameter("handler", callback_type));
        service.methods.push(register);
        service
    }

    #[test]
    fn member_less_stub_does_not_hide_declared_operator() {
        let issues = declaration_issues(vec![
            operator_callback("Handler"),
            callback("Handler", None),
            api_taking("Handler"),
        ]);

        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn repeated_declarations_report_each_issue_once() {
        let unused = declaration_issues(vec![
            operator_callback("Handler"),
            operator_callback("Handler"),
        ]);
        assert_eq!(unused.len(), 1, "{unused:?}");

        let mut overloaded = operator_callback("Handler");
        let mut second = method("operator()");
        second.parameters.push(parameter("value", "int"));
        overloaded.methods.push(second);
        let issues =
            declaration_issues(vec![overloaded.clone(), overloaded, api_taking("Handler")]);
        assert_eq!(issues.len(), 1, "{issues:?}");
    }

    #[test]
    fn ambiguous_parameter_type_is_reported_and_keeps_callbacks_used() {
        let mut first = callback("Callback", Some("a"));
        first.methods.push(method("operator()"));
        let mut second = callback("Callback", Some("b"));
        second.methods.push(method("operator()"));

        let issues = declaration_issues(vec![first, second, api_taking("Callback")]);

        assert!(
            matches!(
                issues.as_slice(),
                [CallbackDeclarationIssue::AmbiguousParameterType { candidates, .. }]
                    if candidates.len() == 2
            ),
            "{issues:?}"
        );
    }

    #[test]
    fn class_method_ambiguous_parameter_type_is_reported() {
        let mut first = callback("Callback", Some("a"));
        first.methods.push(method("operator()"));
        let mut second = callback("Callback", Some("b"));
        second.methods.push(method("operator()"));
        let mut service = api_taking("Callback");
        service.entity_type = EntityType::Class;

        let issues = declaration_issues(vec![first, second, service]);

        assert!(
            matches!(
                issues.as_slice(),
                [CallbackDeclarationIssue::AmbiguousParameterType { candidates, .. }]
                    if candidates.len() == 2
            ),
            "{issues:?}"
        );
    }

    #[test]
    fn class_method_does_not_register_callback_values() {
        let mut service = api_taking("Callback");
        service.entity_type = EntityType::Class;
        let index = CallbackIndex::build(&[ClassDiagram {
            name: "api".to_string(),
            entities: vec![operator_callback("Callback"), service],
            ..ClassDiagram::default()
        }]);

        assert!(index.declaration_issues().is_empty());
        assert!(handler_types(&index).is_empty());
        assert_eq!(
            index.registration_callback_type(&BTreeSet::new(), "Register", 1, 0),
            None
        );
    }

    #[test]
    fn variadic_api_method_resolves_trailing_callback_parameter() {
        let mut service = interface("Service", None);
        let mut register = method("Register");
        let mut rest = parameter("handler", "Callback");
        rest.is_variadic = true;
        register.parameters = vec![parameter("name", "int"), rest];
        service.methods.push(register);
        let index = CallbackIndex::build(&[ClassDiagram {
            name: "api".to_string(),
            entities: vec![operator_callback("Callback"), service],
            ..ClassDiagram::default()
        }]);
        let scope = BTreeSet::from(["Service".to_string()]);

        assert_eq!(
            index.registration_callback_type(&scope, "Register", 3, 2),
            Some("Callback".to_string())
        );
        assert_eq!(
            index.registration_callback_type(&scope, "Register", 2, 1),
            Some("Callback".to_string())
        );
    }

    #[test]
    fn interface_scope_is_unrestricted_when_empty_and_compares_leaves() {
        assert!(interface_in_scope(&BTreeSet::new(), "a.Service"));
        let scope = BTreeSet::from(["b.Service".to_string()]);
        assert!(interface_in_scope(&scope, "a.Service"));
        assert!(!interface_in_scope(&scope, "a.Other"));
    }
}
