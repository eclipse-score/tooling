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

//! Class implementation validation: compare unit design class diagrams with
//! C++ implementation produced by the C++ parser.

use super::shared::{
    best_string_suggestion, candidate_graph, covering_matching_with_unique_rows,
    nonempty_candidate_rows, unique_covering_matching, MatchingOutcome,
};
use crate::models::type_names::{
    method_key, normalize_callable_types, normalize_non_type_template_parameter_type,
    normalize_qualified_name, normalize_type_name, normalized_method, parameter_signature,
    render_type_name,
};
use crate::models::ClassEntityIndex;
use crate::results::{ErrorBuilder, ErrorCategory, ErrorSection};
use crate::Finding;
use crate::ValidationResult;
use class_diagram::{
    ClassTemplateKind, EnumLiteral, FreeFunctionDecl, MemberVariable, Method, MethodModifier,
    NamespaceTypeAlias, Relationship, SimpleEntity, TemplateParameter, TypeAlias, TypeDescription,
};
use source_location::SourceLocation;
use std::collections::{BTreeMap, BTreeSet};

use super::shared::type_matching::{
    optional_parameter_types_exact_match, optional_parameter_types_match, optional_types_match,
    type_descriptions_match, type_has_rooted_name,
};

/// Run design-class-vs-implementation-class validation using indexed inputs.
pub fn validate_class_design_implementation(
    design_classes: &ClassEntityIndex,
    implementation_classes: &ClassEntityIndex,
) -> ValidationResult {
    ClassDesignImplementationValidator::new().run(design_classes, implementation_classes)
}

struct ClassDesignImplementationValidator {
    result: ValidationResult,
}

#[derive(Clone, Copy)]
enum FieldReferenceStyle {
    Quoted,
    Verbatim,
}

enum ParameterDifference {
    Count,
    Name,
    Type,
    Variadic,
    PackExpansion,
}

enum MethodField {
    ReturnType,
    Visibility,
    Parameters,
    TemplateParameters,
    Modifiers,
}

enum TypeAliasDifference {
    TemplateParameters,
    OriginalType,
}

struct FieldDifference {
    field: String,
    design: String,
    implementation: String,
}

impl ClassDesignImplementationValidator {
    fn new() -> Self {
        Self {
            result: ValidationResult::default(),
        }
    }

    fn run(
        mut self,
        design_classes: &ClassEntityIndex,
        implementation_classes: &ClassEntityIndex,
    ) -> ValidationResult {
        self.check_design_classes_have_implementation(design_classes, implementation_classes);
        self.check_design_free_functions_with_implementation(
            design_classes,
            implementation_classes,
        );
        self.check_namespace_type_aliases(design_classes, implementation_classes);
        self.result
    }

    fn check_namespace_type_aliases(
        &mut self,
        design: &ClassEntityIndex,
        implementation: &ClassEntityIndex,
    ) {
        let design_aliases = grouped_namespace_type_aliases(design);
        let conflicted_design_aliases =
            self.detect_conflicting_design_namespace_aliases(&design_aliases);
        let implementations = grouped_namespace_type_aliases(implementation);

        for ((namespace, name), aliases) in design_aliases {
            let design_key = (namespace.clone(), name.clone());
            if conflicted_design_aliases.contains(&design_key) {
                continue;
            }
            let qualified_name = qualified_namespace_alias_name(&namespace, &name);
            let design_alias = aliases[0];
            let candidates = implementations.get(&design_key);
            if candidates.is_some_and(|candidates| {
                candidates
                    .iter()
                    .any(|candidate| type_aliases_match(design_alias, candidate))
            }) {
                continue;
            }
            if let Some(candidate) = candidates.and_then(|candidates| candidates.first()) {
                self.check_type_alias_fields(&qualified_name, design_alias, candidate, || {
                    format_namespace_alias_original_type_mismatch(
                        &qualified_name,
                        design_alias,
                        candidate,
                    )
                });
            } else if let Some((namespace, candidate)) =
                other_namespace_alias_candidate(&implementations, &name, design_alias)
            {
                self.result
                    .add_failure(format_namespace_alias_namespace_mismatch(
                        &qualified_name,
                        &name,
                        namespace,
                        design_alias,
                        candidate,
                    ));
            } else {
                self.result.add_failure(format_missing_namespace_alias(
                    &qualified_name,
                    design_alias,
                ));
            }
        }
    }

    fn detect_conflicting_design_namespace_aliases(
        &mut self,
        design_aliases: &BTreeMap<(String, String), Vec<&TypeAlias>>,
    ) -> BTreeSet<(String, String)> {
        let mut conflicted_design_aliases = BTreeSet::new();
        for ((namespace, name), aliases) in design_aliases {
            let Some((first, rest)) = aliases.split_first() else {
                continue;
            };
            if let Some(conflicting) = rest
                .iter()
                .copied()
                .find(|candidate| !type_aliases_match(first, candidate))
            {
                let qualified_name = qualified_namespace_alias_name(namespace, name);
                self.result
                    .add_failure(format_design_namespace_alias_conflict(
                        &qualified_name,
                        first,
                        conflicting,
                    ));
                conflicted_design_aliases.insert((namespace.clone(), name.clone()));
            }
        }

        conflicted_design_aliases
    }

    fn check_type_alias_fields(
        &mut self,
        qualified_name: &str,
        design: &TypeAlias,
        implementation: &TypeAlias,
        original_type_mismatch: impl Fn() -> Finding,
    ) {
        for difference in type_alias_field_differences(design, implementation) {
            let failure = match difference {
                TypeAliasDifference::TemplateParameters => {
                    format_alias_template_mismatch(qualified_name, design, implementation)
                }
                TypeAliasDifference::OriginalType => original_type_mismatch(),
            };
            self.result.add_failure(failure);
        }
    }

    fn check_design_free_functions_with_implementation(
        &mut self,
        design_classes: &ClassEntityIndex,
        implementation_classes: &ClassEntityIndex,
    ) {
        let design_groups = free_function_groups(design_classes);
        let implementation_groups = free_function_groups(implementation_classes);
        let suggestions = free_function_map(implementation_classes);
        for (name, designs) in design_groups {
            let implementations = implementation_groups
                .get(&name)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let (candidates, used_structural_suffix) = preferred_parameter_candidate_graph(
                &designs,
                implementations,
                |design, implementation| {
                    parameter_types_match_exact(&design.parameters, &implementation.parameters)
                },
                |design, implementation| {
                    parameter_types_match(&design.parameters, &implementation.parameters)
                },
            );
            // Preserve legacy diagnostics for empty rows independently of matching
            // the remaining rows. Ambiguous groups are refined by full field checks.
            for (row, design) in designs.iter().enumerate() {
                if !candidates[row].is_empty() {
                    continue;
                }
                if implementations.len() == 1 {
                    self.append_free_function_comparison_diagnostics(design, implementations[0]);
                    self.check_free_function_fields(design, implementations[0]);
                } else {
                    self.result.add_failure(Self::format_missing_free_function(
                        design,
                        best_string_suggestion(
                            &free_function_key(design),
                            suggestions.keys().map(String::as_str),
                        )
                        .as_deref(),
                    ));
                }
            }
            let used_structural_suffix = nonempty_suffix_rows(&candidates, &used_structural_suffix);
            let (designs, candidates) = nonempty_candidate_rows(&designs, &candidates);
            match callable_covering_matching(
                &designs,
                implementations,
                &candidates,
                free_functions_match,
                &used_structural_suffix,
            ) {
                Ok(matching) => {
                    for (row, column) in matching.into_iter().enumerate() {
                        let design = designs[row];
                        let implementation = implementations[column];
                        self.append_free_function_comparison_diagnostics(design, implementation);
                        if !free_functions_match(design, implementation) {
                            self.check_free_function_fields(design, implementation);
                        }
                    }
                }
                Err(outcome) => self.result.add_failure(format_overload_matching_failure(
                    &format!("free function {name}"),
                    &outcome,
                    designs.iter().map(|function| {
                        (
                            format_function_declaration(
                                &normalize_qualified_name(&function.qualified_name()),
                                &function.parameters,
                            ),
                            &function.source_location,
                        )
                    }),
                    implementations.iter().map(|function| {
                        (
                            format_function_declaration(
                                &normalize_qualified_name(&function.qualified_name()),
                                &function.parameters,
                            ),
                            &function.source_location,
                        )
                    }),
                    callable_candidate_comparisons(
                        &outcome,
                        &designs,
                        implementations,
                        &candidates,
                        |function, _| {
                            (
                                format_function_declaration(
                                    &function.qualified_name(),
                                    &function.parameters,
                                ),
                                &function.source_location,
                            )
                        },
                        free_function_field_differences,
                    ),
                )),
            }
        }
    }

    fn check_free_function_fields(
        &mut self,
        design_function: &FreeFunctionDecl,
        implementation_function: &FreeFunctionDecl,
    ) {
        for difference in free_function_field_differences(design_function, implementation_function)
        {
            self.result.add_failure(Self::format_free_function_mismatch(
                design_function,
                implementation_function,
                &difference.field,
                &difference.design,
                &difference.implementation,
            ));
        }
    }

    fn check_design_classes_have_implementation(
        &mut self,
        design_classes: &ClassEntityIndex,
        implementation_classes: &ClassEntityIndex,
    ) {
        for design_entity in design_classes.entities() {
            let normalized_design_id = normalize_qualified_name(&design_entity.id);
            let mut implementation_entities = implementation_classes
                .entities()
                .filter(|entity| {
                    if is_specialization(entity.template_kind) {
                        specialization_matches_design(&entity.id, &normalized_design_id)
                    } else {
                        normalize_qualified_name(&entity.id)
                            .eq_ignore_ascii_case(&normalized_design_id)
                    }
                })
                .collect::<Vec<_>>();

            if implementation_entities
                .iter()
                .any(|entity| is_specialization(entity.template_kind))
            {
                // A defined primary can be a rejection-only fallback rather than the
                // interface described by the design. Keep it only when its parameters
                // match, but continue to check every matching specialization.
                implementation_entities.retain(|entity| {
                    entity.template_kind != ClassTemplateKind::Primary
                        || template_parameters_match(
                            &design_entity.template_parameters,
                            &entity.template_parameters,
                        )
                });
            }

            if implementation_entities.is_empty() {
                let suggested_class = best_string_suggestion(
                    &design_entity.id,
                    implementation_classes
                        .entities()
                        .map(|entity| entity.id.as_str()),
                );
                self.result.add_failure(Self::format_missing_class(
                    design_entity,
                    suggested_class.as_deref(),
                ));
                continue;
            }

            for implementation_entity in implementation_entities {
                self.append_class_comparison_diagnostics(design_entity, implementation_entity);
                self.check_entity(design_entity, implementation_entity);
            }
        }
    }

    fn append_class_comparison_diagnostics(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
    ) {
        self.result
            .diagnostics
            .debug(|| format_class_comparison_debug(design_entity, implementation_entity));
        self.result
            .diagnostics
            .trace(|| format_entity_trace("Design entity", design_entity));
        self.result
            .diagnostics
            .trace(|| format_entity_trace("Implementation entity", implementation_entity));
    }

    fn append_free_function_comparison_diagnostics(
        &mut self,
        design_function: &FreeFunctionDecl,
        implementation_function: &FreeFunctionDecl,
    ) {
        self.result.diagnostics.debug(|| {
            format_free_function_comparison_debug(design_function, implementation_function)
        });
        self.result
            .diagnostics
            .trace(|| format_free_function_trace("Design free function", design_function));
        self.result.diagnostics.trace(|| {
            format_free_function_trace("Implementation free function", implementation_function)
        });
    }

    fn check_entity(&mut self, design_entity: &SimpleEntity, implementation_entity: &SimpleEntity) {
        if design_entity.entity_type != implementation_entity.entity_type {
            self.result.add_failure(Self::format_mismatch(
                design_entity,
                implementation_entity,
                &design_entity.source_location,
                "entity_type",
                FieldReferenceStyle::Quoted,
                &format!("{:?}", design_entity.entity_type),
                &format!("{:?}", implementation_entity.entity_type),
            ));
        }

        if is_specialization(implementation_entity.template_kind) {
            self.result.diagnostics.debug(|| {
                format!(
                    "Skipping class template-parameter check for design entity {:?} and implementation specialization {:?}: matched by fully qualified base name only; specialization arguments are not validated",
                    design_entity.id, implementation_entity.id,
                )
            });
        } else if !template_parameters_match(
            &design_entity.template_parameters,
            &implementation_entity.template_parameters,
        ) {
            self.result.add_failure(Self::format_mismatch(
                design_entity,
                implementation_entity,
                &design_entity.source_location,
                "template_parameters",
                FieldReferenceStyle::Quoted,
                &render_template_parameters(&design_entity.template_parameters),
                &render_template_parameters(&implementation_entity.template_parameters),
            ));
        }

        self.check_type_aliases(design_entity, implementation_entity);
        self.check_variables(design_entity, implementation_entity);
        self.check_methods(design_entity, implementation_entity);
        self.check_enum_literals(design_entity, implementation_entity);
        self.check_relationships(design_entity, implementation_entity);
    }

    fn check_type_aliases(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
    ) {
        let implementation_aliases = type_alias_map(implementation_entity);
        for design_alias in &design_entity.type_aliases {
            match implementation_aliases.get(design_alias.alias.as_str()) {
                Some(implementation_alias) => {
                    self.check_type_alias_fields(
                        &format!("{}::{}", design_entity.id, design_alias.alias),
                        design_alias,
                        implementation_alias,
                        || {
                            Self::format_mismatch(
                                design_entity,
                                implementation_entity,
                                design_location(design_entity, &design_alias.source_location),
                                &format!(
                                    "type alias \"{}\" original type",
                                    design_alias.alias.as_str()
                                ),
                                FieldReferenceStyle::Verbatim,
                                &design_alias.original_type.raw_text,
                                &implementation_alias.original_type.raw_text,
                            )
                        },
                    );
                }
                None => self.result.add_failure(Self::format_missing_member(
                    design_entity,
                    implementation_entity,
                    design_location(design_entity, &design_alias.source_location),
                    "type_alias",
                    &design_alias.alias,
                    best_string_suggestion(
                        &design_alias.alias,
                        implementation_aliases.keys().copied(),
                    )
                    .as_deref(),
                )),
            }
        }
    }

    fn check_variables(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
    ) {
        let implementation_variables = variable_map(implementation_entity);
        for design_variable in &design_entity.variables {
            match implementation_variables.get(design_variable.name.as_str()) {
                Some(implementation_variable)
                    if member_variables_match(design_variable, implementation_variable) => {}
                Some(implementation_variable) => self.check_variable_fields(
                    design_entity,
                    implementation_entity,
                    design_variable,
                    implementation_variable,
                ),
                None => self.result.add_failure(Self::format_missing_member(
                    design_entity,
                    implementation_entity,
                    design_location(design_entity, &design_variable.source_location),
                    "variable",
                    &design_variable.name,
                    best_string_suggestion(
                        &design_variable.name,
                        implementation_variables.keys().copied(),
                    )
                    .as_deref(),
                )),
            }
        }
    }

    fn check_variable_fields(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
        design_variable: &MemberVariable,
        implementation_variable: &MemberVariable,
    ) {
        let variable_name = &design_variable.name;

        if !optional_types_match(
            &design_variable.data_type,
            &implementation_variable.data_type,
        ) {
            self.result.add_failure(Self::format_mismatch(
                design_entity,
                implementation_entity,
                design_location(design_entity, &design_variable.source_location),
                &format!("variable \"{variable_name}\" data type"),
                FieldReferenceStyle::Verbatim,
                &render_optional_type(&design_variable.data_type),
                &render_optional_type(&implementation_variable.data_type),
            ));
        }

        if design_variable.visibility != implementation_variable.visibility {
            self.result.add_failure(Self::format_mismatch(
                design_entity,
                implementation_entity,
                design_location(design_entity, &design_variable.source_location),
                &format!("variable \"{variable_name}\" visibility"),
                FieldReferenceStyle::Verbatim,
                &format!("{:?}", design_variable.visibility),
                &format!("{:?}", implementation_variable.visibility),
            ));
        }

        if design_variable.is_static != implementation_variable.is_static {
            self.result.add_failure(Self::format_mismatch(
                design_entity,
                implementation_entity,
                design_location(design_entity, &design_variable.source_location),
                &format!("variable \"{variable_name}\" is static"),
                FieldReferenceStyle::Verbatim,
                &format!("{:?}", design_variable.is_static),
                &format!("{:?}", implementation_variable.is_static),
            ));
        }
    }

    fn check_methods(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
    ) {
        let design_groups = method_groups(design_entity);
        let implementation_groups = method_groups(implementation_entity);
        let suggestions = method_map(implementation_entity);
        for (name, designs) in design_groups {
            let implementations = implementation_groups
                .get(&name)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let same_const_qualification = |design: &&Method, implementation: &&Method| {
                design.modifiers.contains(&MethodModifier::Const)
                    == implementation.modifiers.contains(&MethodModifier::Const)
            };
            let (candidates, used_structural_suffix) = preferred_parameter_candidate_graph(
                &designs,
                implementations,
                |design, implementation| {
                    parameter_types_match_exact(&design.parameters, &implementation.parameters)
                        && same_const_qualification(design, implementation)
                },
                |design, implementation| {
                    parameter_types_match(&design.parameters, &implementation.parameters)
                        && same_const_qualification(design, implementation)
                },
            );
            // An unmatched declaration must not hide independent mismatches or
            // contention among declarations that do have candidates.
            for (row, design) in designs.iter().enumerate() {
                if !candidates[row].is_empty() {
                    continue;
                }
                if implementations.len() == 1 {
                    self.check_method_fields(
                        design_entity,
                        implementation_entity,
                        design,
                        implementations[0],
                    );
                } else {
                    self.result.add_failure(Self::format_missing_member(
                        design_entity,
                        implementation_entity,
                        design_location(design_entity, &design.source_location),
                        "method",
                        &method_key(design),
                        best_string_suggestion(
                            &method_key(design),
                            suggestions.keys().map(String::as_str),
                        )
                        .as_deref(),
                    ));
                }
            }
            let used_structural_suffix = nonempty_suffix_rows(&candidates, &used_structural_suffix);
            let (designs, candidates) = nonempty_candidate_rows(&designs, &candidates);
            let fields_match = |design: &Method, implementation: &Method| {
                methods_match(design_entity, implementation_entity, design, implementation)
            };
            match callable_covering_matching(
                &designs,
                implementations,
                &candidates,
                fields_match,
                &used_structural_suffix,
            ) {
                Ok(matching) => {
                    for (row, column) in matching.into_iter().enumerate() {
                        if !fields_match(designs[row], implementations[column]) {
                            self.check_method_fields(
                                design_entity,
                                implementation_entity,
                                designs[row],
                                implementations[column],
                            );
                        }
                    }
                }
                Err(outcome) => self.result.add_failure(format_overload_matching_failure(
                    &format!("method {}::{name}", design_entity.id),
                    &outcome,
                    designs.iter().map(|method| {
                        (
                            format_function_declaration(
                                &format!("{}::{name}", design_entity.id),
                                &method.parameters,
                            ),
                            &method.source_location,
                        )
                    }),
                    implementations.iter().map(|method| {
                        (
                            format_function_declaration(
                                &format!("{}::{name}", implementation_entity.id),
                                &method.parameters,
                            ),
                            &method.source_location,
                        )
                    }),
                    callable_candidate_comparisons(
                        &outcome,
                        &designs,
                        implementations,
                        &candidates,
                        |method, is_implementation| {
                            let owner = if is_implementation {
                                implementation_entity
                            } else {
                                design_entity
                            };
                            (
                                format_function_declaration(
                                    &format!("{}::{}", owner.id, method.name),
                                    &method.parameters,
                                ),
                                &method.source_location,
                            )
                        },
                        |design, implementation| {
                            method_field_differences(
                                design_entity,
                                implementation_entity,
                                design,
                                implementation,
                            )
                        },
                    ),
                )),
            }
        }
    }

    fn check_method_fields(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
        design_method: &Method,
        implementation_method: &Method,
    ) {
        for difference in method_field_differences(
            design_entity,
            implementation_entity,
            design_method,
            implementation_method,
        ) {
            self.result.add_failure(Self::format_mismatch(
                design_entity,
                implementation_entity,
                design_location(design_entity, &design_method.source_location),
                &format!("method \"{}\" {}", design_method.name, difference.field),
                FieldReferenceStyle::Verbatim,
                &difference.design,
                &difference.implementation,
            ));
        }
    }

    fn check_enum_literals(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
    ) {
        let implementation_literals = enum_literal_map(implementation_entity);
        for design_literal in &design_entity.enum_literals {
            match implementation_literals.get(design_literal.name.as_str()) {
                Some(implementation_literal)
                    if enum_literals_match(design_literal, implementation_literal) => {}
                Some(implementation_literal) => self.result.add_failure(Self::format_mismatch(
                    design_entity,
                    implementation_entity,
                    design_location(design_entity, &design_literal.source_location),
                    &format!("{:?}", design_literal.name.as_str()),
                    FieldReferenceStyle::Verbatim,
                    &enum_literal_value(design_literal),
                    &enum_literal_value(implementation_literal),
                )),
                None => self.result.add_failure(Self::format_missing_member(
                    design_entity,
                    implementation_entity,
                    design_location(design_entity, &design_literal.source_location),
                    "enum_literal",
                    &design_literal.name,
                    best_string_suggestion(
                        &design_literal.name,
                        implementation_literals.keys().copied(),
                    )
                    .as_deref(),
                )),
            }
        }
    }

    fn check_relationships(
        &mut self,
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
    ) {
        let implementation_relationships = relationship_map(implementation_entity);
        for design_relationship in &design_entity.relationships {
            let key = relationship_key(design_relationship);
            let display_name = relationship_display_name(design_relationship);
            match implementation_relationships.get(key.as_str()) {
                Some(candidates)
                    if candidates.iter().any(|candidate| {
                        candidate.relation_type == design_relationship.relation_type
                    }) => {}
                Some(candidates) => {
                    let mut candidate_names = candidates
                        .iter()
                        .map(|candidate| relationship_display_name(candidate))
                        .collect::<Vec<_>>();
                    candidate_names.sort();
                    candidate_names.dedup();
                    self.result.add_failure(Self::format_mismatch(
                        design_entity,
                        implementation_entity,
                        design_location(design_entity, &design_relationship.source_location),
                        "relationship type",
                        FieldReferenceStyle::Quoted,
                        &display_name,
                        &candidate_names.join("; "),
                    ))
                }
                None => {
                    let implementation_relationship_names = implementation_entity
                        .relationships
                        .iter()
                        .map(relationship_display_name)
                        .collect::<Vec<_>>();
                    self.result.add_failure(Self::format_missing_member(
                        design_entity,
                        implementation_entity,
                        design_location(design_entity, &design_relationship.source_location),
                        "relationship",
                        &display_name,
                        best_string_suggestion(
                            &display_name,
                            implementation_relationship_names.iter().map(String::as_str),
                        )
                        .as_deref(),
                    ))
                }
            }
        }
    }

    fn format_missing_class(entity: &SimpleEntity, suggested_class: Option<&str>) -> Finding {
        let error = ErrorBuilder::new("class-implementation.missing-class")
            .category(ErrorCategory::Class)
            .at(&entity.source_location)
            .title(format!(
                "class \"{}\" from the unit design not found in the C++ class implementation",
                entity.id
            ))
            .field("class", format!("\"{}\"", entity.id))
            .field(
                "design source file",
                format!("\"{}\"", source_file(&entity.source_location)),
            )
            .field("design source line", source_line(&entity.source_location))
            .fix(format!(
                "add implementation class \"{}\" in the C++ class implementation, or remove it from the unit design",
                entity.id
            ));

        let error = if let Some(suggested_class) = suggested_class {
            error.suggest(&entity.id, Some("class"), suggested_class)
        } else {
            error
        };

        error.build()
    }

    fn format_missing_free_function(
        function: &FreeFunctionDecl,
        suggested_function: Option<&str>,
    ) -> Finding {
        let function_name = free_function_key(function);
        let error = ErrorBuilder::new("class-implementation.missing-free-function")
            .category(ErrorCategory::Class)
            .at(&function.source_location)
            .title(format!(
                "free function \"{function_name}\" from the unit design not found in the C++ implementation"
            ))
            .field("free function", format!("\"{function_name}\""))
            .field(
                "design source file",
                format!("\"{}\"", source_file(&function.source_location)),
            )
            .field("design source line", source_line(&function.source_location))
            .fix(format!(
                "add free function \"{function_name}\" to the C++ implementation, or remove it from the unit design"
            ));

        let error = if let Some(suggested_function) = suggested_function {
            error.suggest(&function_name, Some("free function"), suggested_function)
        } else {
            error
        };

        error.build()
    }

    fn format_free_function_mismatch(
        design_function: &FreeFunctionDecl,
        implementation_function: &FreeFunctionDecl,
        field: &str,
        design_value: &str,
        implementation_value: &str,
    ) -> Finding {
        let function_name = normalize_qualified_name(&design_function.qualified_name());
        ErrorBuilder::new("class-implementation.free-function-mismatch")
            .category(ErrorCategory::Implementation)
            .at(&design_function.source_location)
            .at(&implementation_function.source_location)
            .title(format!(
                "field {field} on free function \"{function_name}\" differs between the unit design and the C++ implementation"
            ))
            .field("free function", format!("\"{function_name}\""))
            .field("field", field)
            .field("design value", design_value)
            .field(
                "design source file",
                format!("\"{}\"", source_file(&design_function.source_location)),
            )
            .field(
                "design source line",
                source_line(&design_function.source_location),
            )
            .field("implementation value", implementation_value)
            .field(
                "implementation source file",
                format!(
                    "\"{}\"",
                    source_file(&implementation_function.source_location)
                ),
            )
            .field(
                "implementation source line",
                source_line(&implementation_function.source_location),
            )
            .fix(format!(
                "make {field} on free function \"{function_name}\" consistent between the unit design and the C++ implementation"
            ))
            .build()
    }

    fn format_missing_member(
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
        design_location: &SourceLocation,
        member_type: &str,
        member_name: &str,
        suggested_member: Option<&str>,
    ) -> Finding {
        let error = ErrorBuilder::new("class-implementation.missing-member")
            .category(ErrorCategory::Member)
            .at(design_location)
            .title(format!(
                "{member_type} \"{member_name}\" from entity \"{}\" in the unit design not found in the C++ class implementation",
                design_entity.id
            ))
            .field("entity", format!("\"{}\"", design_entity.id))
            .field("member", format!("{member_type} \"{member_name}\""))
            .field(
                "design source file",
                format!("\"{}\"", source_file(design_location)),
            )
            .field("design source line", source_line(design_location))
            .fix(format!(
                "add {member_type} \"{member_name}\" to entity \"{}\" in the C++ class implementation, or remove it from the unit design",
                design_entity.id
            ));

        let error = if is_specialization(implementation_entity.template_kind) {
            error
                .field(
                    "implementation entity",
                    format!("\"{}\"", implementation_entity.id),
                )
                .field(
                    "implementation source file",
                    format!(
                        "\"{}\"",
                        source_file(&implementation_entity.source_location)
                    ),
                )
                .field(
                    "implementation source line",
                    source_line(&implementation_entity.source_location),
                )
        } else {
            error
        };

        let error = if let Some(suggested_member) = suggested_member {
            error.suggest(member_name, Some(member_type), suggested_member)
        } else {
            error
        };

        error.build()
    }

    fn format_mismatch(
        design_entity: &SimpleEntity,
        implementation_entity: &SimpleEntity,
        design_location: &SourceLocation,
        field: &str,
        field_reference_style: FieldReferenceStyle,
        design_value: &str,
        implementation_value: &str,
    ) -> Finding {
        let field_reference = format_field_reference(field, field_reference_style);

        let error = ErrorBuilder::new("class-implementation.field-mismatch")
            .category(ErrorCategory::Implementation)
            .at(design_location)
            .at(&implementation_entity.source_location)
            .title(format!(
                "field {field_reference} on entity \"{}\" differs between the unit design and the C++ class implementation",
                design_entity.id,
            ))
            .field("entity", format!("\"{}\"", design_entity.id))
            .field("field", field)
            .field("design value", design_value)
            .field(
                "design source file",
                format!("\"{}\"", source_file(design_location)),
            )
            .field("design source line", source_line(design_location));

        let error = if is_specialization(implementation_entity.template_kind) {
            error.field(
                "implementation entity",
                format!("\"{}\"", implementation_entity.id),
            )
        } else {
            error
        };

        error
            .field("implementation value", implementation_value)
            .field(
                "implementation source file",
                format!("\"{}\"", source_file(&implementation_entity.source_location)),
            )
            .field(
                "implementation source line",
                source_line(&implementation_entity.source_location),
            )
            .fix(format!(
                "make {field_reference} in entity \"{}\" consistent between the unit design and the C++ class implementation",
                design_entity.id
            ))
            .build()
    }
}

fn method_groups(entity: &SimpleEntity) -> BTreeMap<String, Vec<&Method>> {
    let mut groups: BTreeMap<String, Vec<(Method, &Method)>> = BTreeMap::new();
    for method in &entity.methods {
        let normalized = normalized_method(method);
        let group = groups
            .entry(method_name_for_matching(entity, method))
            .or_default();
        if !group.iter().any(|(existing, _)| *existing == normalized) {
            group.push((normalized, method));
        }
    }
    groups
        .into_iter()
        .map(|(name, group)| (name, group.into_iter().map(|(_, method)| method).collect()))
        .collect()
}

fn free_function_groups(index: &ClassEntityIndex) -> BTreeMap<String, Vec<&FreeFunctionDecl>> {
    let mut groups: BTreeMap<String, Vec<(FreeFunctionDecl, &FreeFunctionDecl)>> = BTreeMap::new();
    for function in index.free_functions() {
        let normalized = normalized_free_function(function);
        let group = groups
            .entry(normalize_qualified_name(&function.qualified_name()))
            .or_default();
        if !group.iter().any(|(existing, _)| *existing == normalized) {
            group.push((normalized, function));
        }
    }
    groups
        .into_iter()
        .map(|(name, group)| {
            (
                name,
                group.into_iter().map(|(_, function)| function).collect(),
            )
        })
        .collect()
}

/// Normalize spelling only; preserve list lengths and constraints.
fn normalized_free_function(function: &FreeFunctionDecl) -> FreeFunctionDecl {
    let mut normalized = function.clone();
    normalized.source_location = SourceLocation::new("", 0);
    normalized.enclosing_namespace_id = normalized
        .enclosing_namespace_id
        .as_deref()
        .map(normalize_qualified_name);
    normalize_callable_types(
        &mut normalized.return_type,
        &mut normalized.parameters,
        &mut normalized.template_parameters,
    );
    normalized
}

#[derive(Debug, PartialEq, Eq)]
enum OverloadMatchingFailure {
    NoSolution,
    NoFieldConsistentSolution,
    AmbiguousStructuralSuffix,
}

/// Refine ambiguous candidates by field checks; suffix assignments must be unique.
fn callable_covering_matching<T>(
    designs: &[&T],
    implementations: &[&T],
    candidates: &[Vec<usize>],
    fields_match: impl Fn(&T, &T) -> bool,
    suffix_rows: &[bool],
) -> Result<Vec<usize>, OverloadMatchingFailure> {
    match unique_covering_matching(candidates, implementations.len()) {
        MatchingOutcome::Ambiguous => {
            let valid_candidates = candidates
                .iter()
                .enumerate()
                .map(|(row, columns)| {
                    columns
                        .iter()
                        .copied()
                        .filter(|&column| fields_match(designs[row], implementations[column]))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            match covering_matching_with_unique_rows(
                &valid_candidates,
                implementations.len(),
                |row| suffix_rows[row],
            ) {
                MatchingOutcome::Unique(matching) => Ok(matching),
                MatchingOutcome::Ambiguous => {
                    Err(OverloadMatchingFailure::AmbiguousStructuralSuffix)
                }
                MatchingOutcome::NoSolution => {
                    Err(OverloadMatchingFailure::NoFieldConsistentSolution)
                }
            }
        }
        MatchingOutcome::Unique(matching) => Ok(matching),
        MatchingOutcome::NoSolution => Err(OverloadMatchingFailure::NoSolution),
    }
}

struct OverloadComparisons {
    designs: Vec<ErrorSection>,
    every_design_has_valid_candidate: bool,
}

fn declaration_section(
    title: String,
    declaration: String,
    source: &SourceLocation,
) -> ErrorSection {
    ErrorSection::new(title)
        .field("Declaration", declaration)
        .field("Source file", format!("\"{}\"", source_file(source)))
        .field("Source line", source_line(source))
}

fn callable_candidate_comparisons<'a, T>(
    outcome: &OverloadMatchingFailure,
    designs: &[&'a T],
    implementations: &[&'a T],
    candidates: &[Vec<usize>],
    declaration: impl Fn(&'a T, bool) -> (String, &'a SourceLocation),
    differences: impl Fn(&T, &T) -> Vec<FieldDifference>,
) -> Option<OverloadComparisons> {
    if matches!(outcome, OverloadMatchingFailure::NoSolution) {
        return None;
    }

    let sort_key = |(declaration, source): &(String, &SourceLocation)| {
        (declaration.clone(), source_file(source), source.display().1)
    };
    // Sort diagnostic indices only; candidate and matching priorities stay unchanged.
    let mut columns = candidates.iter().flatten().copied().collect::<Vec<_>>();
    columns.sort_unstable();
    columns.dedup();
    columns.sort_by_key(|&column| sort_key(&declaration(implementations[column], true)));
    let mut rows = (0..designs.len()).collect::<Vec<_>>();
    rows.sort_by_key(|&row| sort_key(&declaration(designs[row], false)));
    let mut sections = Vec::new();
    let mut every_design_has_valid_candidate = true;
    for (index, row) in rows.into_iter().enumerate() {
        let (design, design_source) = declaration(designs[row], false);
        let section = declaration_section(format!("Design {}", index + 1), design, design_source);
        let (section, has_valid_candidate) = design_candidate_comparison(
            section,
            designs[row],
            implementations,
            &candidates[row],
            &columns,
            &declaration,
            &differences,
        );
        every_design_has_valid_candidate &= has_valid_candidate;
        sections.push(section);
    }
    Some(OverloadComparisons {
        designs: sections,
        every_design_has_valid_candidate,
    })
}

fn design_candidate_comparison<'a, T>(
    mut section: ErrorSection,
    design: &'a T,
    implementations: &[&'a T],
    candidates: &[usize],
    columns: &[usize],
    declaration: &impl Fn(&'a T, bool) -> (String, &'a SourceLocation),
    differences: &impl Fn(&T, &T) -> Vec<FieldDifference>,
) -> (ErrorSection, bool) {
    let mut has_valid_candidate = false;
    for (candidate_id, &column) in columns.iter().enumerate() {
        if !candidates.contains(&column) {
            continue;
        }
        let (implementation, implementation_source) = declaration(implementations[column], true);
        let differences = differences(design, implementations[column]);
        has_valid_candidate |= differences.is_empty();
        section = section.section(candidate_comparison_section(
            candidate_id + 1,
            implementation,
            implementation_source,
            differences,
        ));
    }
    (section, has_valid_candidate)
}

fn candidate_comparison_section(
    candidate_number: usize,
    declaration: String,
    source: &SourceLocation,
    differences: Vec<FieldDifference>,
) -> ErrorSection {
    let candidate =
        declaration_section(format!("Candidate {candidate_number}"), declaration, source);
    if differences.is_empty() {
        candidate.field("Field checks", "All fields match")
    } else {
        candidate.section(ErrorSection::new("Differences").table(
            ["Field", "Design value", "Candidate value"],
            differences.into_iter().map(|difference| {
                [
                    difference.field,
                    difference.design,
                    difference.implementation,
                ]
            }),
        ))
    }
}

fn format_overload_matching_failure<'a>(
    name: &str,
    outcome: &OverloadMatchingFailure,
    design: impl Iterator<Item = (String, &'a SourceLocation)>,
    implementation: impl Iterator<Item = (String, &'a SourceLocation)>,
    comparisons: Option<OverloadComparisons>,
) -> Finding {
    if !matches!(outcome, OverloadMatchingFailure::NoSolution) {
        let comparisons =
            comparisons.expect("field-checked failures require candidate comparisons");
        let (rule, title, reason, fix) = if matches!(
            outcome,
            OverloadMatchingFailure::AmbiguousStructuralSuffix
        ) {
            (
                "class-implementation.ambiguous-overload",
                "ambiguous structural suffix overload matching",
                "A design declaration matches multiple implementation declarations in one-to-one assignments satisfying all field checks.",
                "Use more fully qualified parameter type names in the design to identify the intended implementation overloads.",
            )
        } else if comparisons.every_design_has_valid_candidate {
            (
                "class-implementation.overload-mismatch",
                "no field-consistent overload matching covers all design declarations",
                "Each design declaration has a matching candidate, but no assignment can give every design a different implementation declaration. An implementation declaration cannot cover multiple design declarations.",
                "Provide a separate matching implementation for each design declaration, or correct the design to avoid describing the same implementation twice.",
            )
        } else {
            (
                "class-implementation.overload-mismatch",
                "no field-consistent overload matching covers all design declarations",
                "Parameter-compatible candidates exist, but no one-to-one assignment satisfies all field checks.",
                "Correct the design or implementation so that each design declaration can be assigned a distinct candidate satisfying all field checks.",
            )
        };
        let mut error = ErrorBuilder::new(rule)
            .category(ErrorCategory::Implementation)
            .at_all(design.map(|(_, location)| location))
            .title(format!("{title} for {name}"))
            .field("Reason", reason);
        for section in comparisons.designs {
            error = error.section(section);
        }
        return error.fix(fix).build();
    }
    let design = design.collect::<Vec<_>>();
    let implementation = implementation.collect::<Vec<_>>();
    let (title, reason, fix) = match outcome {
        OverloadMatchingFailure::NoSolution => (
            "no injective overload matching covers all design declarations",
            "Design declarations compete for the same implementation declarations. No one-to-one matching can cover all design declarations.",
            "Provide distinct matching implementation overloads or correct the design so that each design declaration can select a different implementation declaration.",
        ),
        OverloadMatchingFailure::NoFieldConsistentSolution
        | OverloadMatchingFailure::AmbiguousStructuralSuffix => {
            unreachable!("only no-solution failures use flat diagnostics")
        }
    };
    let error = ErrorBuilder::new("class-implementation.overload-mismatch")
        .category(ErrorCategory::Implementation)
        .at_all(design.iter().map(|(_, location)| *location))
        .title(format!("{title} for {name}"))
        .field("Reason", reason);
    let error = append_declaration_fields(error, "Design", design);
    let error = append_declaration_fields(error, "Implementation", implementation);
    error.fix(fix).build()
}

fn append_declaration_fields<'a>(
    mut error: ErrorBuilder,
    label: &str,
    items: impl IntoIterator<Item = (String, &'a SourceLocation)>,
) -> ErrorBuilder {
    // Sort only diagnostic values, never candidates or matching priorities.
    // Keep identical rendered declarations, including identical locations.
    let mut items = items.into_iter().collect::<Vec<_>>();
    items.sort_by_key(|(declaration, location)| {
        (
            declaration.clone(),
            source_file(location),
            location.display().1,
        )
    });
    let numbered = items.len() != 1;
    for (index, (declaration, location)) in items.into_iter().enumerate() {
        let suffix = if numbered {
            format!(" {}", index + 1)
        } else {
            String::new()
        };
        error = error
            .field(format!("{label} value{suffix}"), declaration)
            .field(
                format!("{label} source file{suffix}"),
                format!("\"{}\"", source_file(location)),
            )
            .field(
                format!("{label} source line{suffix}"),
                source_line(location),
            );
    }
    error
}

fn format_function_declaration(
    name: &str,
    parameters: &[class_diagram::FunctionArgument],
) -> String {
    // Diagnostic spelling is raw: do not normalize types or literal whitespace.
    let parameters = parameters.iter().map(|parameter| {
        if parameter.is_variadic {
            return "...".to_string();
        }

        let mut rendered = match (
            parameter.name.is_empty(),
            parameter.param_type.as_ref().map(|ty| ty.raw_text.as_str()),
        ) {
            (true, data_type) => data_type.unwrap_or("<unknown>").to_string(),
            (false, data_type) => {
                format!("{}: {}", parameter.name, data_type.unwrap_or("<unknown>"))
            }
        };
        if parameter.is_pack_expansion {
            rendered.push_str("...");
        }
        rendered
    });
    format!("{name}({})", render_joined(parameters))
}

fn format_field_reference(field: &str, style: FieldReferenceStyle) -> String {
    match style {
        FieldReferenceStyle::Quoted => format!("\"{field}\""),
        FieldReferenceStyle::Verbatim => field.to_string(),
    }
}

/// Location reported for a design member: the member's own when a merged
/// declaration brought it from another diagram, else the entity's.
fn design_location<'a>(entity: &'a SimpleEntity, member: &'a SourceLocation) -> &'a SourceLocation {
    if member.file == entity.source_location.file {
        &entity.source_location
    } else {
        member
    }
}

fn source_file(source_location: &SourceLocation) -> String {
    let (file, _) = source_location.display();

    if file.is_empty() {
        "<unknown>".to_string()
    } else {
        file
    }
}

fn source_line(source_location: &SourceLocation) -> String {
    let (_, line) = source_location.display();

    if line == 0 {
        "<unknown>".to_string()
    } else {
        line.to_string()
    }
}

fn format_class_comparison_debug(
    design_entity: &SimpleEntity,
    implementation_entity: &SimpleEntity,
) -> String {
    format!(
        "Comparing design entity {:?} with implementation entity {:?}",
        design_entity.id, implementation_entity.id
    )
}

fn format_free_function_comparison_debug(
    design_function: &FreeFunctionDecl,
    implementation_function: &FreeFunctionDecl,
) -> String {
    format!(
        "Comparing design free function {:?} with implementation free function {:?}",
        design_function.qualified_name(),
        implementation_function.qualified_name()
    )
}

fn format_free_function_trace(label: &str, function: &FreeFunctionDecl) -> String {
    format!(
        "{label} {:?} details:\n\
         namespace={:?}\n\
         return_type={:?}\n\
         parameters={:?}\n\
         template_parameters={:?}",
        function.qualified_name(),
        function.enclosing_namespace_id,
        function.return_type,
        function.parameters,
        function.template_parameters,
    )
}

fn format_entity_trace(label: &str, entity: &SimpleEntity) -> String {
    format!(
        "{label} {:?} details:\n\
         name={:?}\n\
         namespace={:?}\n\
         type={:?}\n\
         type_aliases={:?}\n\
         variables={:?}\n\
         methods={:?}\n\
         template_parameters={:?}\n\
         enum_literals={:?}\n\
         relationships={:?}",
        entity.id,
        entity.name,
        entity.enclosing_namespace_id,
        entity.entity_type,
        entity.type_aliases,
        entity.variables,
        entity.methods,
        entity.template_parameters,
        entity.enum_literals,
        entity.relationships
    )
}

fn type_alias_map(entity: &SimpleEntity) -> BTreeMap<&str, &TypeAlias> {
    entity
        .type_aliases
        .iter()
        .map(|type_alias| (type_alias.alias.as_str(), type_alias))
        .collect()
}

fn namespace_alias_key(alias: &NamespaceTypeAlias) -> (String, String) {
    (
        alias
            .enclosing_namespace_id
            .as_deref()
            .map(normalize_qualified_name)
            .unwrap_or_default(),
        alias.type_alias.alias.clone(),
    )
}

fn qualified_namespace_alias_name(namespace: &str, name: &str) -> String {
    if namespace.is_empty() {
        name.to_string()
    } else {
        format!("{namespace}::{name}")
    }
}

fn grouped_namespace_type_aliases<'a>(
    index: &'a ClassEntityIndex,
) -> BTreeMap<(String, String), Vec<&'a TypeAlias>> {
    let mut grouped: BTreeMap<(String, String), Vec<&'a TypeAlias>> = BTreeMap::new();
    for alias in index.namespace_type_aliases() {
        let (namespace, name) = namespace_alias_key(alias);
        grouped
            .entry((namespace, name))
            .or_default()
            .push(&alias.type_alias);
    }
    grouped
}

fn other_namespace_alias_candidate<'a>(
    implementations: &'a BTreeMap<(String, String), Vec<&'a TypeAlias>>,
    name: &str,
    design: &TypeAlias,
) -> Option<(&'a String, &'a TypeAlias)> {
    implementations
        .iter()
        .filter(|((_, candidate_name), _)| candidate_name == name)
        .flat_map(|((namespace, _), aliases)| aliases.iter().map(move |alias| (namespace, *alias)))
        .min_by_key(|(namespace, candidate)| {
            (
                !type_aliases_match(design, candidate),
                *namespace,
                source_file(&candidate.source_location),
                source_line(&candidate.source_location),
                &candidate.original_type.raw_text,
            )
        })
}

fn format_namespace_alias_original_type_mismatch(
    qualified_name: &str,
    design: &TypeAlias,
    implementation: &TypeAlias,
) -> Finding {
    ErrorBuilder::new("class-implementation.namespace-alias-type-mismatch")
        .category(ErrorCategory::Implementation)
        .at(&design.source_location)
        .at(&implementation.source_location)
        .title(format!("original type of namespace type alias \"{qualified_name}\" differs between the unit design and the C++ implementation"))
        .field("type alias", format!("\"{qualified_name}\""))
        .field("design value", &design.original_type.raw_text)
        .field("design source file", format!("\"{}\"", source_file(&design.source_location)))
        .field("design source line", source_line(&design.source_location))
        .field("implementation value", &implementation.original_type.raw_text)
        .field("implementation source file", format!("\"{}\"", source_file(&implementation.source_location)))
        .field("implementation source line", source_line(&implementation.source_location))
        .fix(format!("make the original type of namespace type alias \"{qualified_name}\" consistent between the unit design and the C++ implementation"))
        .build()
}

fn format_design_namespace_alias_conflict(
    qualified_name: &str,
    first: &TypeAlias,
    second: &TypeAlias,
) -> Finding {
    ErrorBuilder::new("class-implementation.conflicting-design-alias")
        .category(ErrorCategory::Class)
        .at(&first.source_location)
        .at(&second.source_location)
        .title(format!("namespace type alias \"{qualified_name}\" is re-declared with a conflicting definition in the unit design"))
        .field("type alias", format!("\"{qualified_name}\""))
        .field(
            "first design value",
            format!(
                "original type: {}; template parameters: {}",
                first.original_type.raw_text,
                render_template_parameters(&first.template_parameters)
            ),
        )
        .field(
            "first design source file",
            format!("\"{}\"", source_file(&first.source_location)),
        )
        .field("first design source line", source_line(&first.source_location))
        .field(
            "conflicting design value",
            format!(
                "original type: {}; template parameters: {}",
                second.original_type.raw_text,
                render_template_parameters(&second.template_parameters)
            ),
        )
        .field(
            "conflicting design source file",
            format!("\"{}\"", source_file(&second.source_location)),
        )
        .field(
            "conflicting design source line",
            source_line(&second.source_location),
        )
        .fix(format!(
            "make every declaration of namespace type alias \"{qualified_name}\" in the unit design consistent, or rename one of the conflicting aliases"
        ))
        .build()
}

fn format_namespace_alias_namespace_mismatch(
    qualified_name: &str,
    name: &str,
    namespace: &str,
    design: &TypeAlias,
    implementation: &TypeAlias,
) -> Finding {
    let implementation_name = if namespace.is_empty() {
        name.to_string()
    } else {
        format!("{namespace}::{name}")
    };
    ErrorBuilder::new("class-implementation.namespace-alias-mismatch")
        .category(ErrorCategory::Implementation)
        .at(&design.source_location)
        .at(&implementation.source_location)
        .title(format!("namespace of type alias \"{name}\" differs between the unit design and the C++ implementation"))
        .field("design type alias", format!("\"{qualified_name}\""))
        .field("design source file", format!("\"{}\"", source_file(&design.source_location)))
        .field("design source line", source_line(&design.source_location))
        .field("implementation type alias", format!("\"{implementation_name}\""))
        .field("implementation source file", format!("\"{}\"", source_file(&implementation.source_location)))
        .field("implementation source line", source_line(&implementation.source_location))
        .fix(format!("align the C++ namespace of type alias \"{implementation_name}\" with the unit design declaration \"{qualified_name}\""))
        .build()
}

fn format_missing_namespace_alias(qualified_name: &str, design: &TypeAlias) -> Finding {
    ErrorBuilder::new("class-implementation.missing-namespace-alias")
        .category(ErrorCategory::Implementation)
        .at(&design.source_location)
        .title(format!("namespace type alias \"{qualified_name}\" is declared in the unit design but missing from the C++ implementation"))
        .field("type alias", format!("\"{qualified_name}\""))
        .field("design source file", format!("\"{}\"", source_file(&design.source_location)))
        .field("design source line", source_line(&design.source_location))
        .fix(format!("add namespace type alias \"{qualified_name}\" to the C++ implementation or remove it from the unit design"))
        .build()
}

fn type_aliases_match(design_alias: &TypeAlias, implementation_alias: &TypeAlias) -> bool {
    design_alias.alias == implementation_alias.alias
        && type_alias_field_differences(design_alias, implementation_alias).is_empty()
}

fn type_alias_field_differences(
    design: &TypeAlias,
    implementation: &TypeAlias,
) -> Vec<TypeAliasDifference> {
    let mut differences = Vec::new();
    if !alias_template_parameters_match(
        &design.template_parameters,
        &implementation.template_parameters,
    ) {
        differences.push(TypeAliasDifference::TemplateParameters);
    }
    if !type_descriptions_match(&design.original_type, &implementation.original_type) {
        differences.push(TypeAliasDifference::OriginalType);
    }
    differences
}

fn alias_template_parameters_match(
    design: &Option<Vec<TemplateParameter>>,
    implementation: &Option<Vec<TemplateParameter>>,
) -> bool {
    let Some(design) = design else {
        return true;
    };
    implementation
        .as_ref()
        .is_some_and(|implementation| template_parameter_lists_match(design, implementation))
}

fn format_alias_template_mismatch(
    qualified_name: &str,
    design: &TypeAlias,
    implementation: &TypeAlias,
) -> Finding {
    ErrorBuilder::new("class-implementation.namespace-alias-template-mismatch")
        .category(ErrorCategory::Implementation)
        .at(&design.source_location)
        .at(&implementation.source_location)
        .title(format!("template parameters of type alias \"{qualified_name}\" differ between the unit design and the C++ implementation"))
        .field("type alias", format!("\"{qualified_name}\""))
        .field("design template parameters", render_template_parameters(&design.template_parameters))
        .field("design source file", format!("\"{}\"", source_file(&design.source_location)))
        .field("design source line", source_line(&design.source_location))
        .field("implementation template parameters", render_template_parameters(&implementation.template_parameters))
        .field("implementation source file", format!("\"{}\"", source_file(&implementation.source_location)))
        .field("implementation source line", source_line(&implementation.source_location))
        .fix(format!("make the explicitly modeled template parameters of type alias \"{qualified_name}\" match the implementation by position, kind, name and pack marker"))
        .build()
}

fn variable_map(entity: &SimpleEntity) -> BTreeMap<&str, &MemberVariable> {
    entity
        .variables
        .iter()
        .map(|variable| (variable.name.as_str(), variable))
        .collect()
}

fn member_variables_match(
    design_variable: &MemberVariable,
    implementation_variable: &MemberVariable,
) -> bool {
    design_variable.name == implementation_variable.name
        && optional_types_match(
            &design_variable.data_type,
            &implementation_variable.data_type,
        )
        && design_variable.visibility == implementation_variable.visibility
        && design_variable.is_static == implementation_variable.is_static
}

fn free_function_map(index: &ClassEntityIndex) -> BTreeMap<String, &FreeFunctionDecl> {
    index
        .free_functions()
        .map(|function| (free_function_key(function), function))
        .collect()
}

fn method_map(entity: &SimpleEntity) -> BTreeMap<String, &Method> {
    entity
        .methods
        .iter()
        .map(|method| (method_key_for_matching(entity, method), method))
        .collect()
}

fn conversion_target(method: &Method) -> Option<&str> {
    method.conversion_target.as_deref()
}

/// Align libclang's owner-qualified alias spelling with the local alias name.
/// Compare whole names only; never expand aliases or interpret type declarators.
fn normalize_conversion_type_name(entity: &SimpleEntity, ty: &str) -> String {
    let normalized = normalize_type_name(ty);
    let owner = normalize_qualified_name(&entity.id);
    let local_owner = specialization_base_id(&owner)
        .rsplit("::")
        .next()
        .unwrap_or(&owner);
    for alias in &entity.type_aliases {
        if normalized == format!("{owner}::{}", alias.alias)
            || normalized == format!("{local_owner}::{}", alias.alias)
        {
            return alias.alias.clone();
        }
    }
    normalized
}

fn method_name_for_matching(entity: &SimpleEntity, method: &Method) -> String {
    conversion_target(method).map_or_else(
        || method.name.clone(),
        |target| {
            format!(
                "operator {}",
                normalize_conversion_type_name(entity, target)
            )
        },
    )
}

fn method_key_for_matching(entity: &SimpleEntity, method: &Method) -> String {
    if conversion_target(method).is_none() {
        return method_key(method);
    }
    let mut canonical = method.clone();
    canonical.name = method_name_for_matching(entity, method);
    method_key(&canonical)
}

/// Compare return types and, for conversions, require each target to match its return type.
fn method_return_types_match(
    design_entity: &SimpleEntity,
    implementation_entity: &SimpleEntity,
    design_method: &Method,
    implementation_method: &Method,
) -> bool {
    let design_is_conversion = conversion_target(design_method).is_some();
    let implementation_is_conversion = conversion_target(implementation_method).is_some();
    if !design_is_conversion && !implementation_is_conversion {
        return optional_types_match(
            &design_method.return_type,
            &implementation_method.return_type,
        );
    }

    if design_is_conversion != implementation_is_conversion {
        return false;
    }

    let design_return = design_method
        .return_type
        .as_ref()
        .map(|ty| normalize_conversion_type_name(design_entity, &ty.raw_text));
    let implementation_return = implementation_method
        .return_type
        .as_ref()
        .map(|ty| normalize_conversion_type_name(implementation_entity, &ty.raw_text));
    if !optional_types_match(
        &design_method.return_type,
        &implementation_method.return_type,
    ) && design_return != implementation_return
    {
        return false;
    }

    design_return.is_some()
        && implementation_return.is_some()
        && conversion_target(design_method)
            .map(|target| normalize_conversion_type_name(design_entity, target))
            == design_return
        && conversion_target(implementation_method)
            .map(|target| normalize_conversion_type_name(implementation_entity, target))
            == implementation_return
}

fn methods_match(
    design_entity: &SimpleEntity,
    implementation_entity: &SimpleEntity,
    design_method: &Method,
    implementation_method: &Method,
) -> bool {
    method_name_for_matching(design_entity, design_method)
        == method_name_for_matching(implementation_entity, implementation_method)
        && method_field_mismatches(
            design_entity,
            implementation_entity,
            design_method,
            implementation_method,
        )
        .next()
        .is_none()
}

fn method_field_mismatches<'a>(
    design_entity: &'a SimpleEntity,
    implementation_entity: &'a SimpleEntity,
    design: &'a Method,
    implementation: &'a Method,
) -> impl Iterator<Item = MethodField> + 'a {
    [
        MethodField::ReturnType,
        MethodField::Visibility,
        MethodField::Parameters,
        MethodField::TemplateParameters,
        MethodField::Modifiers,
    ]
    .into_iter()
    .filter(move |field| match field {
        MethodField::ReturnType => {
            !method_return_types_match(design_entity, implementation_entity, design, implementation)
        }
        MethodField::Visibility => design.visibility != implementation.visibility,
        MethodField::Parameters => {
            !parameters_match(&design.parameters, &implementation.parameters)
        }
        MethodField::TemplateParameters => !template_parameters_match(
            &design.template_parameters,
            &implementation.template_parameters,
        ),
        MethodField::Modifiers => design.modifiers != implementation.modifiers,
    })
}

fn template_parameters_match(
    design: &Option<Vec<TemplateParameter>>,
    implementation: &Option<Vec<TemplateParameter>>,
) -> bool {
    match (design, implementation) {
        (None, None) => true,
        (Some(design), Some(implementation)) => {
            template_parameter_lists_match(design, implementation)
        }
        _ => false,
    }
}

fn template_parameter_lists_match(
    design: &[TemplateParameter],
    implementation: &[TemplateParameter],
) -> bool {
    parameter_count_matches(design.len(), implementation.len())
        && design
            .iter()
            .zip(implementation)
            .all(|(design, implementation)| {
                // Omitting a name in the design leaves only that name unconstrained.
                if !design.name().is_empty() && design.name() != implementation.name() {
                    return false;
                }

                match (design, implementation) {
                    (
                        TemplateParameter::Type {
                            is_pack: design_pack,
                            default_type: design_default,
                            ..
                        },
                        TemplateParameter::Type {
                            is_pack: implementation_pack,
                            default_type: implementation_default,
                            ..
                        },
                    ) => {
                        design_pack == implementation_pack
                            && design_default.as_ref().is_none_or(|design| {
                                implementation_default
                                    .as_ref()
                                    .is_some_and(|implementation| {
                                        type_descriptions_match(design, implementation)
                                    })
                            })
                    }
                    (
                        TemplateParameter::NonType {
                            value_type: design_type,
                            is_pack: design_pack,
                            ..
                        },
                        TemplateParameter::NonType {
                            value_type: implementation_type,
                            is_pack: implementation_pack,
                            ..
                        },
                    ) => {
                        design_pack == implementation_pack
                            && normalize_non_type_template_parameter_type(design_type)
                                == normalize_non_type_template_parameter_type(implementation_type)
                    }
                    (
                        TemplateParameter::Template {
                            parameters: design_parameters,
                            is_pack: design_pack,
                            ..
                        },
                        TemplateParameter::Template {
                            parameters: implementation_parameters,
                            is_pack: implementation_pack,
                            ..
                        },
                    ) => {
                        design_pack == implementation_pack
                            && template_parameter_lists_match(
                                design_parameters,
                                implementation_parameters,
                            )
                    }
                    _ => false,
                }
            })
}

fn parameters_match(
    design_parameters: &[class_diagram::FunctionArgument],
    implementation_parameters: &[class_diagram::FunctionArgument],
) -> bool {
    parameter_types_match(design_parameters, implementation_parameters)
        && design_parameters
            .iter()
            .zip(implementation_parameters)
            .all(|(design, implementation)| design.name == implementation.name)
}

/// Parameter compatibility excludes names, return types, visibility, template
/// declarations and modifiers. Method candidates additionally require equal const
/// qualification; remaining fields are checked only after selection.
fn parameter_types_match(
    design: &[class_diagram::FunctionArgument],
    implementation: &[class_diagram::FunctionArgument],
) -> bool {
    parameter_types_match_with(design, implementation, optional_parameter_types_match)
}

fn parameter_types_match_exact(
    design: &[class_diagram::FunctionArgument],
    implementation: &[class_diagram::FunctionArgument],
) -> bool {
    parameter_types_match_with(design, implementation, optional_parameter_types_exact_match)
}

fn parameter_types_match_with(
    design: &[class_diagram::FunctionArgument],
    implementation: &[class_diagram::FunctionArgument],
    parameter_type_matches: impl Fn(&Option<TypeDescription>, &Option<TypeDescription>) -> bool,
) -> bool {
    parameter_count_matches(design.len(), implementation.len())
        && design
            .iter()
            .zip(implementation)
            .all(|(design, implementation)| {
                parameter_type_matches(&design.param_type, &implementation.param_type)
                    && design.is_variadic == implementation.is_variadic
                    && design.is_pack_expansion == implementation.is_pack_expansion
            })
}

fn preferred_parameter_candidate_graph<T>(
    designs: &[T],
    implementations: &[T],
    exact_matches: impl Fn(&T, &T) -> bool,
    fallback_matches: impl Fn(&T, &T) -> bool,
) -> (Vec<Vec<usize>>, Vec<bool>) {
    let exact_candidates = candidate_graph(designs, implementations, &exact_matches);
    let (candidates, suffix_rows) = designs
        .iter()
        .zip(exact_candidates)
        .map(|(design, exact_candidates)| {
            if !exact_candidates.is_empty() {
                return (exact_candidates, false);
            }
            let fallback_candidates: Vec<_> = implementations
                .iter()
                .enumerate()
                .filter_map(|(column, implementation)| {
                    fallback_matches(design, implementation).then_some(column)
                })
                .collect();
            let used_suffix = !fallback_candidates.is_empty();
            (fallback_candidates, used_suffix)
        })
        .unzip();
    (candidates, suffix_rows)
}

fn nonempty_suffix_rows(candidates: &[Vec<usize>], suffix_rows: &[bool]) -> Vec<bool> {
    candidates
        .iter()
        .zip(suffix_rows)
        .filter_map(|(candidates, &used_suffix)| (!candidates.is_empty()).then_some(used_suffix))
        .collect()
}

fn parameter_count_matches(design: usize, implementation: usize) -> bool {
    if design == 0 {
        implementation == 0
    } else {
        design <= implementation
    }
}

fn free_function_key(function: &FreeFunctionDecl) -> String {
    let parameter_types = parameter_signature(&function.parameters);
    format!(
        "{}({parameter_types})",
        normalize_qualified_name(&function.qualified_name())
    )
}

fn parameter_differences(
    design_parameters: &[class_diagram::FunctionArgument],
    implementation_parameters: &[class_diagram::FunctionArgument],
) -> Vec<(ParameterDifference, String, String)> {
    if !parameter_count_matches(design_parameters.len(), implementation_parameters.len()) {
        return vec![(
            ParameterDifference::Count,
            format_parameter_count(design_parameters),
            format_parameter_count(implementation_parameters),
        )];
    }

    let mut differences = Vec::new();
    for (design_parameter, implementation_parameter) in
        design_parameters.iter().zip(implementation_parameters)
    {
        if design_parameter.name != implementation_parameter.name {
            differences.push((
                ParameterDifference::Name,
                format_parameter(design_parameter),
                format_parameter(implementation_parameter),
            ));
        }

        if !optional_parameter_types_match(
            &design_parameter.param_type,
            &implementation_parameter.param_type,
        ) {
            differences.push((
                ParameterDifference::Type,
                format_parameter(design_parameter),
                format_parameter(implementation_parameter),
            ));
        }

        if design_parameter.is_variadic != implementation_parameter.is_variadic {
            differences.push((
                ParameterDifference::Variadic,
                format_method_parameters(design_parameters),
                format_method_parameters(implementation_parameters),
            ));
        }

        if design_parameter.is_pack_expansion != implementation_parameter.is_pack_expansion {
            differences.push((
                ParameterDifference::PackExpansion,
                format_method_parameters(design_parameters),
                format_method_parameters(implementation_parameters),
            ));
        }
    }

    differences
}

fn parameter_difference_name(difference: ParameterDifference) -> &'static str {
    match difference {
        ParameterDifference::Count => "count",
        ParameterDifference::Name => "name",
        ParameterDifference::Type => "type",
        ParameterDifference::Variadic => "variadic",
        ParameterDifference::PackExpansion => "pack expansion",
    }
}

fn parameter_field_differences(
    design: &[class_diagram::FunctionArgument],
    implementation: &[class_diagram::FunctionArgument],
) -> Vec<FieldDifference> {
    parameter_differences(design, implementation)
        .into_iter()
        .map(|(difference, design, implementation)| FieldDifference {
            field: format!("parameter {}", parameter_difference_name(difference)),
            design,
            implementation,
        })
        .collect()
}

fn free_function_field_differences(
    design: &FreeFunctionDecl,
    implementation: &FreeFunctionDecl,
) -> Vec<FieldDifference> {
    let mut differences = Vec::new();
    if !optional_types_match(&design.return_type, &implementation.return_type) {
        differences.push(FieldDifference {
            field: "return type".to_string(),
            design: render_optional_type(&design.return_type),
            implementation: render_optional_type(&implementation.return_type),
        });
    }
    if !template_parameters_match(
        &design.template_parameters,
        &implementation.template_parameters,
    ) {
        differences.push(FieldDifference {
            field: "template parameters".to_string(),
            design: render_template_parameters(&design.template_parameters),
            implementation: render_template_parameters(&implementation.template_parameters),
        });
    }
    differences.extend(parameter_field_differences(
        &design.parameters,
        &implementation.parameters,
    ));
    differences
}

fn method_field_differences(
    design_entity: &SimpleEntity,
    implementation_entity: &SimpleEntity,
    design: &Method,
    implementation: &Method,
) -> Vec<FieldDifference> {
    let mut differences = Vec::new();
    for field in
        method_field_mismatches(design_entity, implementation_entity, design, implementation)
    {
        let (field, design, implementation) = match field {
            MethodField::ReturnType => (
                "return type",
                render_optional_type(&design.return_type),
                render_optional_type(&implementation.return_type),
            ),
            MethodField::Visibility => (
                "visibility",
                format!("{:?}", design.visibility),
                format!("{:?}", implementation.visibility),
            ),
            MethodField::Parameters => {
                differences.extend(parameter_field_differences(
                    &design.parameters,
                    &implementation.parameters,
                ));
                continue;
            }
            MethodField::TemplateParameters => (
                "template parameters",
                render_template_parameters(&design.template_parameters),
                render_template_parameters(&implementation.template_parameters),
            ),
            MethodField::Modifiers => (
                "modifiers",
                format!("{:?}", design.modifiers),
                format!("{:?}", implementation.modifiers),
            ),
        };
        differences.push(FieldDifference {
            field: field.to_string(),
            design,
            implementation,
        });
    }
    differences
}

fn free_functions_match(
    design_function: &FreeFunctionDecl,
    implementation_function: &FreeFunctionDecl,
) -> bool {
    normalize_qualified_name(&design_function.qualified_name())
        == normalize_qualified_name(&implementation_function.qualified_name())
        && optional_types_match(
            &design_function.return_type,
            &implementation_function.return_type,
        )
        && parameters_match(
            &design_function.parameters,
            &implementation_function.parameters,
        )
        && template_parameters_match(
            &design_function.template_parameters,
            &implementation_function.template_parameters,
        )
}

fn render_optional_value<T, F>(value: Option<T>, default: &str, format_value: F) -> String
where
    F: FnOnce(T) -> String,
{
    value
        .map(format_value)
        .unwrap_or_else(|| default.to_string())
}

fn render_list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", render_joined(items))
}

fn render_joined(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(", ")
}

fn render_optional_type(type_name: &Option<TypeDescription>) -> String {
    render_optional_value(type_name.as_ref(), "None", render_recorded_type)
}

fn render_parameter_type(type_name: &Option<TypeDescription>) -> String {
    render_optional_value(type_name.as_ref(), "<unknown>", render_recorded_type)
}

fn render_recorded_type(ty: &TypeDescription) -> String {
    if ty.expression.as_ref().is_some_and(type_has_rooted_name) {
        ty.raw_text.clone()
    } else {
        render_type_name(&ty.raw_text)
    }
}

fn format_parameter(parameter: &class_diagram::FunctionArgument) -> String {
    if parameter.name.is_empty() {
        render_parameter_type(&parameter.param_type)
    } else {
        format!(
            "{}: {}",
            parameter.name,
            render_parameter_type(&parameter.param_type),
        )
    }
}

fn format_parameter_list(parameters: &[class_diagram::FunctionArgument]) -> String {
    parameters
        .iter()
        .map(|parameter| {
            if parameter.is_variadic {
                return "...".to_string();
            }

            let mut rendered = format_parameter(parameter);
            if parameter.is_pack_expansion {
                rendered.push_str("...");
            }
            rendered
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_method_parameters(parameters: &[class_diagram::FunctionArgument]) -> String {
    format!("({})", format_parameter_list(parameters))
}

fn format_parameter_count(parameters: &[class_diagram::FunctionArgument]) -> String {
    let count = parameters.len();
    let label = if count == 1 {
        "parameter"
    } else {
        "parameters"
    };
    format!(
        "{} {} {}",
        count,
        label,
        format_method_parameters(parameters)
    )
}

fn render_template_parameters(template_parameters: &Option<Vec<TemplateParameter>>) -> String {
    render_optional_value(template_parameters.as_deref(), "None", |parameters| {
        render_list(parameters.iter().map(render_template_parameter))
    })
}

fn render_template_parameter(parameter: &TemplateParameter) -> String {
    let content = match parameter {
        TemplateParameter::Type {
            name,
            is_pack,
            default_type,
        } => render_template_parameter_default(
            render_template_parameter_name(name, *is_pack),
            default_type,
        ),
        TemplateParameter::NonType { .. } | TemplateParameter::Template { .. } => {
            render_template_parameter_content(parameter)
        }
    };
    format!("\"{content}\"")
}

fn render_template_parameter_name(name: &str, is_pack: bool) -> String {
    format!("{}{}", name, template_pack_marker(is_pack))
}

fn render_template_parameter_list(parameters: &[TemplateParameter]) -> String {
    render_joined(parameters.iter().map(render_template_parameter_content))
}

fn render_template_parameter_content(parameter: &TemplateParameter) -> String {
    match parameter {
        TemplateParameter::Type {
            name,
            is_pack,
            default_type,
        } => render_template_parameter_default(
            render_template_parameter_declaration("typename", name, *is_pack),
            default_type,
        ),
        TemplateParameter::NonType {
            name,
            value_type,
            is_pack,
        } => render_template_parameter_declaration(value_type, name, *is_pack),
        TemplateParameter::Template {
            name,
            parameters,
            is_pack,
        } => render_template_parameter_declaration(
            &format!(
                "template <{}> typename",
                render_template_parameter_list(parameters)
            ),
            name,
            *is_pack,
        ),
    }
}

fn render_template_parameter_declaration(prefix: &str, name: &str, is_pack: bool) -> String {
    let mut declaration = format!("{}{}", prefix.trim(), template_pack_marker(is_pack));
    if !name.is_empty() {
        declaration.push(' ');
        declaration.push_str(name);
    }
    declaration
}

fn render_template_parameter_default(
    declaration: String,
    default_type: &Option<TypeDescription>,
) -> String {
    match default_type {
        Some(default_type) => format!("{declaration} = {}", default_type.raw_text),
        None => declaration,
    }
}

fn template_pack_marker(is_pack: bool) -> &'static str {
    if is_pack {
        "..."
    } else {
        ""
    }
}

fn is_specialization(kind: ClassTemplateKind) -> bool {
    matches!(
        kind,
        ClassTemplateKind::PartialSpecialization | ClassTemplateKind::ExplicitSpecialization
    )
}

fn specialization_base_id(id: &str) -> &str {
    trailing_template_arguments_start(id).map_or(id, |start| id[..start].trim())
}

fn trailing_template_arguments_start(id: &str) -> Option<usize> {
    let mut angle_depth = 0usize;
    let mut specialization_arguments_start = None;

    for (index, character) in id.char_indices() {
        match character {
            '<' if angle_depth == 0 => {
                specialization_arguments_start = Some(index);
                angle_depth = 1;
            }
            '<' => angle_depth += 1,
            '>' if angle_depth > 0 => {
                angle_depth -= 1;
                if angle_depth == 0 {
                    let suffix = id[index + character.len_utf8()..].trim_start();
                    if suffix.is_empty() {
                        return specialization_arguments_start;
                    }
                    if suffix.starts_with("::") {
                        specialization_arguments_start = None;
                    }
                }
            }
            _ => {}
        }
    }

    None
}

fn specialization_matches_design(implementation_id: &str, normalized_design_id: &str) -> bool {
    normalize_qualified_name(specialization_base_id(implementation_id))
        .eq_ignore_ascii_case(normalized_design_id)
}

fn enum_literal_map(entity: &SimpleEntity) -> BTreeMap<&str, &EnumLiteral> {
    entity
        .enum_literals
        .iter()
        .map(|literal| (literal.name.as_str(), literal))
        .collect()
}

fn enum_literals_match(design_literal: &EnumLiteral, implementation_literal: &EnumLiteral) -> bool {
    design_literal.name == implementation_literal.name
        && design_literal.value == implementation_literal.value
}

fn enum_literal_value(literal: &EnumLiteral) -> String {
    match &literal.value {
        Some(value) => format!("{:?}", value),
        None => "None".to_string(),
    }
}

fn relationship_map(entity: &SimpleEntity) -> BTreeMap<String, Vec<&Relationship>> {
    let mut relationships: BTreeMap<String, Vec<&Relationship>> = BTreeMap::new();
    for relationship in &entity.relationships {
        relationships
            .entry(relationship_key(relationship))
            .or_default()
            .push(relationship);
    }
    relationships
}

fn relationship_key(relationship: &Relationship) -> String {
    format!(
        "{} -> {}",
        normalize_qualified_name(&relationship.source),
        normalize_qualified_name(&relationship.target)
    )
}

fn relationship_display_name(relationship: &Relationship) -> String {
    format!(
        "{} -> {:?} -> {}",
        normalize_qualified_name(&relationship.source),
        relationship.relation_type,
        normalize_qualified_name(&relationship.target)
    )
}

#[cfg(test)]
#[path = "test/class_design_implementation_validator_test.rs"]
mod tests;
