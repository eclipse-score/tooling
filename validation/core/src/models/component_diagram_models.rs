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

mod component_diagram_merge;

use std::collections::BTreeMap;

use super::EntityKey;
use crate::{ErrorBuilder, ErrorCategory, ValidationResult};
pub use component_diagram::{
    ComponentRelationType, ComponentType, EndpointRole, LogicComponent, LogicRelation,
};

/// Validation-specific helpers for component metamodel entities.
pub trait LogicComponentExt {
    /// Canonical match key: last id segment (lowercased).
    fn match_key(&self) -> String;

    fn is_component(&self) -> bool;

    fn is_unit(&self) -> bool;

    fn is_interface(&self) -> bool;

    /// Returns `true` for `<<SEooC>>` package entities (dependable elements).
    fn is_seooc_package(&self) -> bool;
}

impl LogicComponentExt for LogicComponent {
    fn match_key(&self) -> String {
        self.id
            .rsplit('.')
            .next()
            .unwrap_or(&self.id)
            .to_lowercase()
    }

    fn is_component(&self) -> bool {
        self.stereotype.as_deref() == Some("component")
    }

    fn is_unit(&self) -> bool {
        self.stereotype.as_deref() == Some("unit")
    }

    fn is_interface(&self) -> bool {
        self.element_type == ComponentType::Interface
    }

    fn is_seooc_package(&self) -> bool {
        self.stereotype.as_deref() == Some("SEooC")
    }
}

/// Collection of raw PlantUML entities read from FlatBuffers files.
///
/// Symmetric peer of [`BazelInput`]: produced by [`ComponentDiagramReader`] and
/// consumed by [`to_diagram_architecture`](ComponentDiagramInputs::to_diagram_architecture).
pub struct ComponentDiagramInputs {
    pub entities: Vec<LogicComponent>,
}

impl ComponentDiagramInputs {
    /// Build a [`ComponentDiagramArchitecture`] index from these diagram inputs.
    pub fn to_diagram_architecture(
        &self,
        result: &mut ValidationResult,
    ) -> ComponentDiagramArchitecture {
        ComponentDiagramArchitecture::from_entities(&self.entities, result)
    }
}

/// Indexed entity key-maps derived from the parsed PlantUML diagram entities.
///
/// Built via [`ComponentDiagramInputs::to_diagram_architecture`].
pub struct ComponentDiagramArchitecture {
    /// `<<SEooC>>` package entities, keyed with `parent = None`.
    pub seooc_set: BTreeMap<EntityKey, LogicComponent>,
    /// `<<component>>` entities, keyed with `parent = Some(..)`.
    pub comp_set: BTreeMap<EntityKey, LogicComponent>,
    pub unit_set: BTreeMap<EntityKey, LogicComponent>,
    /// Full raw entity list, kept for debug output.
    pub entities: Vec<LogicComponent>,
}

impl ComponentDiagramArchitecture {
    /// Index `entities` by stereotype and parent key.
    ///
    /// `<<SEooC>>` go into `seooc_set`;
    /// `<<component>>` go into `comp_set`;
    /// `<<unit>>` go into `unit_set`.
    /// Duplicates (same [`EntityKey`]) are reported via `result`, except
    /// benign re-declarations of the exact same entity across multiple
    /// `static` files (see [`Self::build_set`]), which are merged instead.
    fn from_entities(entities: &[LogicComponent], result: &mut ValidationResult) -> Self {
        let id_index = EntityIdIndex::new(entities);
        let mut seen: BTreeMap<&str, &LogicComponent> = BTreeMap::new();
        let mut folded: BTreeMap<String, Vec<&LogicComponent>> = BTreeMap::new();
        for entity in entities {
            // Same id: benign re-declaration (merged in build_set) or a conflicting one.
            if let Some(prev) = seen.get(entity.id.as_str()) {
                if let Some(field) =
                    component_diagram_merge::conflicting_declaration_field(prev, entity)
                {
                    result.add_failure(
                        component_diagram_merge::format_conflicting_declaration_error(
                            prev, entity, field,
                        ),
                    );
                }
                continue;
            }
            seen.insert(entity.id.as_str(), entity);
            let peers = folded.entry(entity.id.to_lowercase()).or_default();
            let collision = peers
                .iter()
                .find(|peer| collision_class(peer) == collision_class(entity))
                .copied();
            peers.push(entity);
            if let Some(prev) = collision {
                let kind = entity_kind_name(entity);
                let name = entity.match_key();
                let parent =
                    entity_parent_key(entity, &id_index).unwrap_or_else(|| "<none>".to_string());
                let ((source_file, source_line), (duplicate_file, duplicate_line)) =
                    ordered_source_locations(&prev.source_location, &entity.source_location);
                result.add_failure(
                    ErrorBuilder::new("component-model.duplicate-entity")
                        .category(ErrorCategory::Design)
                        .at(&prev.source_location)
                        .at(&entity.source_location)
                        .title(format!(
                            "{kind} \"{name}\" is defined more than once in the component diagram."
                        ))
                        .field(kind, format!("\"{name}\""))
                        .field("parent", &parent)
                        .field("component source file", format!("\"{source_file}\""))
                        .field("component source line", source_line.to_string())
                        .field("duplicate source file", format!("\"{duplicate_file}\""))
                        .field("duplicate source line", duplicate_line.to_string())
                        .fix(format!(
                            "keep only one {kind} \"{name}\" under \"{parent}\", or rename one of the duplicate entities"
                        ))
                        .build(),
                );
            }
        }

        component_diagram_merge::check_single_home_decomposition(entities, &id_index, result);

        let seoocs: Vec<&LogicComponent> = entities
            .iter()
            .filter(|entity| entity.is_seooc_package())
            .collect();
        let components: Vec<&LogicComponent> = entities
            .iter()
            .filter(|entity| entity.is_component())
            .collect();
        let units: Vec<&LogicComponent> =
            entities.iter().filter(|entity| entity.is_unit()).collect();

        let seooc_set = Self::build_set(&seoocs, &id_index, result);
        let comp_set = Self::build_set(&components, &id_index, result);
        let unit_set = Self::build_set(&units, &id_index, result);

        Self {
            seooc_set,
            comp_set,
            unit_set,
            entities: entities.to_vec(),
        }
    }

    fn build_set(
        items: &[&LogicComponent],
        id_index: &EntityIdIndex,
        result: &mut ValidationResult,
    ) -> BTreeMap<EntityKey, LogicComponent> {
        let mut set: BTreeMap<EntityKey, LogicComponent> = BTreeMap::new();
        for entity in items {
            let name = entity.match_key();
            let parent_key = match &entity.parent_id {
                Some(parent_id) => match id_index.lookup(parent_id) {
                    IdLookup::Found(parent) => Some(parent.id.to_lowercase()),
                    problem => {
                        let kind = entity_kind_name(entity);
                        let name = entity.match_key();
                        let (source_file, source_line) = entity.source_location.display();
                        let (rule, title_reason, fix) = if matches!(problem, IdLookup::Ambiguous) {
                            (
                                "component-model.ambiguous-parent",
                                "references a parent that matches several entities differing only in letter case",
                                format!("use the exact id of the parent of {kind} \"{name}\""),
                            )
                        } else {
                            (
                                "component-model.unknown-parent",
                                "references a parent that is not defined in the component diagram.",
                                format!("update the parent reference for {kind} \"{name}\", or add the missing parent entity in the component diagram"),
                            )
                        };
                        result.add_failure(
                            ErrorBuilder::new(rule)
                                .category(ErrorCategory::Design)
                                .at(&entity.source_location)
                                .title(format!("{kind} \"{name}\" {title_reason}"))
                                .field(kind, format!("\"{name}\""))
                                .field("parent", format!("\"{parent_id}\""))
                                .field("component source file", format!("\"{source_file}\""))
                                .field("component source line", source_line.to_string())
                                .fix(fix)
                                .build(),
                        );
                        None
                    }
                },
                None => None,
            };
            let key = (name, parent_key);
            // Benign re-declaration: merge relations instead of overwriting.
            if let Some(existing) = set.get_mut(&key) {
                if existing.id == entity.id {
                    component_diagram_merge::merge_relations(existing, entity);
                    continue;
                }
            }
            if let Some(prev) = set.insert(key.clone(), (*entity).clone()) {
                if prev.id.to_lowercase() == entity.id.to_lowercase() {
                    continue;
                }
                let kind = entity_kind_name(entity);
                let name = entity.match_key();
                let parent = key.1.as_deref().unwrap_or("<none>");
                let ((source_file, source_line), (duplicate_file, duplicate_line)) =
                    ordered_source_locations(&prev.source_location, &entity.source_location);
                result.add_failure(
                    ErrorBuilder::new("component-model.duplicate-entity")
                        .category(ErrorCategory::Design)
                        .at(&prev.source_location)
                        .at(&entity.source_location)
                        .title(format!(
                            "{kind} \"{name}\" is defined more than once in the component diagram."
                        ))
                        .field(kind, format!("\"{name}\""))
                        .field("parent", parent)
                        .field("component source file", format!("\"{source_file}\""))
                        .field("component source line", source_line.to_string())
                        .field("duplicate source file", format!("\"{duplicate_file}\""))
                        .field("duplicate source line", duplicate_line.to_string())
                        .fix(
                            format!(
                                "keep only one {kind} \"{name}\" under \"{parent}\", or rename one of the duplicate entities"
                            ),
                        )
                        .build(),
                );
            }
        }
        set
    }
}

fn entity_kind_name(entity: &LogicComponent) -> &'static str {
    if entity.is_unit() {
        "unit"
    } else if entity.is_component() {
        "component"
    } else if entity.is_interface() {
        "interface"
    } else if entity.is_seooc_package() {
        "dependable element"
    } else {
        "entity"
    }
}

/// Result of resolving an id reference against an [`EntityIdIndex`].
pub enum IdLookup<'a> {
    Found(&'a LogicComponent),
    /// No exact match and several entities differing only in case.
    Ambiguous,
    Missing,
}

/// Exact id lookup; a case-insensitive match is used only when it is unique.
pub struct EntityIdIndex<'a> {
    exact: BTreeMap<&'a str, &'a LogicComponent>,
    folded: BTreeMap<String, Vec<&'a LogicComponent>>,
}

impl<'a> EntityIdIndex<'a> {
    pub fn new(entities: &'a [LogicComponent]) -> Self {
        let mut exact: BTreeMap<&'a str, &'a LogicComponent> = BTreeMap::new();
        let mut folded: BTreeMap<String, Vec<&'a LogicComponent>> = BTreeMap::new();
        for entity in entities {
            if exact.contains_key(entity.id.as_str()) {
                continue;
            }
            exact.insert(entity.id.as_str(), entity);
            folded
                .entry(entity.id.to_lowercase())
                .or_default()
                .push(entity);
        }
        Self { exact, folded }
    }

    pub fn lookup(&self, id: &str) -> IdLookup<'a> {
        if let Some(entity) = self.exact.get(id) {
            return IdLookup::Found(entity);
        }
        match self.folded.get(&id.to_lowercase()).map(Vec::as_slice) {
            Some([only]) => IdLookup::Found(only),
            Some([_, _, ..]) => IdLookup::Ambiguous,
            _ => IdLookup::Missing,
        }
    }

    pub fn get(&self, id: &str) -> Option<&'a LogicComponent> {
        match self.lookup(id) {
            IdLookup::Found(entity) => Some(entity),
            IdLookup::Ambiguous | IdLookup::Missing => None,
        }
    }
}

/// Two entities of one class must differ in more than letter case. Architecture
/// elements (`<<SEooC>>`, `<<component>>`, `<<unit>>`) form one class because
/// they are matched to Bazel case-insensitively; every other element type is its own class.
#[derive(PartialEq)]
enum CollisionClass {
    Architecture,
    Other(ComponentType),
}

fn is_architecture_element(entity: &LogicComponent) -> bool {
    entity.is_seooc_package() || entity.is_component() || entity.is_unit()
}

fn collision_class(entity: &LogicComponent) -> CollisionClass {
    if is_architecture_element(entity) {
        CollisionClass::Architecture
    } else {
        CollisionClass::Other(entity.element_type)
    }
}

fn entity_parent_key(entity: &LogicComponent, id_index: &EntityIdIndex) -> Option<String> {
    entity.parent_id.as_deref().map(|parent_id| {
        id_index
            .get(parent_id)
            .map(|parent| parent.id.to_lowercase())
            .unwrap_or_else(|| parent_id.to_string())
    })
}

fn ordered_source_locations(
    left: &source_location::SourceLocation,
    right: &source_location::SourceLocation,
) -> ((String, u32), (String, u32)) {
    let left_display = left.display();
    let right_display = right.display();

    if (left_display.0.as_str(), left_display.1) <= (right_display.0.as_str(), right_display.1) {
        (left_display, right_display)
    } else {
        (right_display, left_display)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validators::fixtures::dummy_source_location;

    fn relation(target: &str) -> LogicRelation {
        LogicRelation {
            target: target.to_string(),
            annotation: None,
            relation_type: ComponentRelationType::Association,
            source_role: EndpointRole::None,
            source_location: dummy_source_location(),
        }
    }

    fn entity(
        id: &str,
        alias: Option<&str>,
        parent_id: Option<&str>,
        element_type: ComponentType,
        stereotype: Option<&str>,
        relations: Vec<LogicRelation>,
    ) -> LogicComponent {
        LogicComponent {
            id: id.to_string(),
            name: alias.map(str::to_string),
            alias: alias.map(str::to_string),
            parent_id: parent_id.map(str::to_string),
            element_type,
            stereotype: stereotype.map(str::to_string),
            relations,
            source_location: dummy_source_location(),
        }
    }

    #[test]
    fn interfaces_and_relations_are_indexed_for_future_sequence_validation() {
        let inputs = ComponentDiagramInputs {
            entities: vec![
                entity(
                    "safety_software_seooc_example",
                    Some("safety_software_seooc_example"),
                    None,
                    ComponentType::Package,
                    Some("SEooC"),
                    Vec::new(),
                ),
                entity(
                    "safety_software_seooc_example.component_example",
                    Some("component_example"),
                    Some("safety_software_seooc_example"),
                    ComponentType::Component,
                    Some("component"),
                    Vec::new(),
                ),
                entity(
                    "safety_software_seooc_example.InternalInterface",
                    Some("InternalInterface"),
                    Some("safety_software_seooc_example"),
                    ComponentType::Interface,
                    None,
                    Vec::new(),
                ),
                entity(
                    "safety_software_seooc_example.component_example.unit_1",
                    Some("unit_1"),
                    Some("safety_software_seooc_example.component_example"),
                    ComponentType::Component,
                    Some("unit"),
                    vec![relation("safety_software_seooc_example.InternalInterface")],
                ),
            ],
        };

        let mut result = ValidationResult::default();
        let architecture = inputs.to_diagram_architecture(&mut result);

        assert!(result.is_empty());
        assert!(architecture
            .entities
            .iter()
            .find(|entity| entity.id == "safety_software_seooc_example.InternalInterface")
            .expect("expected interface entity")
            .is_interface());
        assert_eq!(
            architecture
                .entities
                .iter()
                .find(|entity| {
                    entity.id == "safety_software_seooc_example.component_example.unit_1"
                })
                .expect("expected unit entity")
                .relations[0]
                .target,
            "safety_software_seooc_example.InternalInterface"
        );
    }

    #[test]
    fn reports_duplicate_entity_id() {
        let inputs = ComponentDiagramInputs {
            entities: vec![
                entity(
                    "MyDE",
                    Some("my_de"),
                    None,
                    ComponentType::Package,
                    Some("SEooC"),
                    Vec::new(),
                ),
                entity(
                    "myDE",
                    Some("other_alias"),
                    None,
                    ComponentType::Component,
                    Some("component"),
                    Vec::new(),
                ),
            ],
        };

        let mut set_result = ValidationResult::default();
        let _architecture = inputs.to_diagram_architecture(&mut set_result);

        assert!(
            set_result
                .failures
                .iter()
                .any(|message| message
                    .contains("is defined more than once in the component diagram")),
            "Expected duplicate component-diagram entity error, got: {:?}",
            set_result.failures
        );
    }

    #[test]
    fn resolves_qualified_parent_declared_elsewhere_in_the_merged_inputs() {
        let inputs = ComponentDiagramInputs {
            entities: vec![
                entity(
                    "a.b",
                    None,
                    Some("a"),
                    ComponentType::Component,
                    Some("component"),
                    Vec::new(),
                ),
                entity(
                    "a",
                    None,
                    None,
                    ComponentType::Package,
                    Some("SEooC"),
                    Vec::new(),
                ),
                entity(
                    "a.b.C",
                    None,
                    Some("a.b"),
                    ComponentType::Component,
                    Some("unit"),
                    Vec::new(),
                ),
            ],
        };

        let mut result = ValidationResult::default();
        let architecture = inputs.to_diagram_architecture(&mut result);

        assert!(
            result.is_empty(),
            "unexpected failures: {:?}",
            result.failures
        );
        assert!(architecture
            .unit_set
            .contains_key(&("c".to_string(), Some("a.b".to_string()))));
    }

    #[test]
    fn reports_qualified_component_whose_prefix_parent_is_declared_nowhere() {
        let inputs = ComponentDiagramInputs {
            entities: vec![entity(
                "a.b.C",
                None,
                Some("a.b"),
                ComponentType::Component,
                Some("component"),
                Vec::new(),
            )],
        };

        let mut result = ValidationResult::default();
        let _architecture = inputs.to_diagram_architecture(&mut result);

        assert!(
            result.failures.iter().any(|message| message.contains(
                "Component \"c\" references a parent that is not defined in the component diagram."
            )),
            "Expected unresolved parent error, got: {:?}",
            result.failures
        );
    }

    #[test]
    fn reports_unresolved_parent_id() {
        let inputs = ComponentDiagramInputs {
            entities: vec![
                entity(
                    "MyDE",
                    Some("my_de"),
                    None,
                    ComponentType::Package,
                    Some("SEooC"),
                    Vec::new(),
                ),
                entity(
                    "comp_a",
                    Some("comp_a"),
                    Some("NonExistent"),
                    ComponentType::Component,
                    Some("component"),
                    Vec::new(),
                ),
            ],
        };

        let mut set_result = ValidationResult::default();
        let _architecture = inputs.to_diagram_architecture(&mut set_result);

        assert!(
            set_result
                .failures
                .iter()
                .any(|message| message.contains(
                    "Component \"comp_a\" references a parent that is not defined in the component diagram."
                )),
            "Expected unresolved parent error, got: {:?}",
            set_result.failures
        );
    }

    fn case_only_entities(unit_first: bool) -> Vec<LogicComponent> {
        let unit = entity(
            "de.comp.runtime",
            None,
            Some("de.comp"),
            ComponentType::Component,
            Some("unit"),
            Vec::new(),
        );
        let interface = entity(
            "de.comp.Runtime",
            None,
            Some("de.comp"),
            ComponentType::Interface,
            None,
            Vec::new(),
        );
        let mut entities = vec![
            entity(
                "de",
                None,
                None,
                ComponentType::Package,
                Some("SEooC"),
                Vec::new(),
            ),
            entity(
                "de.comp",
                None,
                Some("de"),
                ComponentType::Component,
                Some("component"),
                Vec::new(),
            ),
        ];
        if unit_first {
            entities.extend([unit, interface]);
        } else {
            entities.extend([interface, unit]);
        }
        entities.push(entity(
            "de.comp.runtime.inner",
            None,
            Some("de.comp.runtime"),
            ComponentType::Component,
            Some("component"),
            Vec::new(),
        ));
        entities
    }

    #[test]
    fn allows_unit_and_interface_differing_only_in_case() {
        for unit_first in [true, false] {
            let inputs = ComponentDiagramInputs {
                entities: case_only_entities(unit_first),
            };
            let mut result = ValidationResult::default();
            let architecture = inputs.to_diagram_architecture(&mut result);

            assert!(
                result.is_empty(),
                "unexpected failures: {:?}",
                result.failures
            );
            assert_eq!(architecture.entities.len(), 5);
            assert!(architecture
                .unit_set
                .contains_key(&("runtime".to_string(), Some("de.comp".to_string()))));
            assert!(architecture
                .comp_set
                .contains_key(&("inner".to_string(), Some("de.comp.runtime".to_string()))));
        }
    }

    #[test]
    fn exact_parent_wins_over_case_folded_peer() {
        let entities = case_only_entities(false);
        let index = EntityIdIndex::new(&entities);
        assert!(index.get("de.comp.runtime").unwrap().is_unit());
        assert!(index.get("de.comp.Runtime").unwrap().is_interface());
        assert!(index.get("DE.COMP.RUNTIME").is_none());
        assert_eq!(index.get("DE.Comp").unwrap().id, "de.comp");
    }

    #[test]
    fn reports_ambiguous_case_folded_parent_reference() {
        let mut entities = case_only_entities(true);
        entities.push(entity(
            "orphan",
            None,
            Some("DE.COMP.RUNTIME"),
            ComponentType::Component,
            Some("component"),
            Vec::new(),
        ));
        let mut result = ValidationResult::default();
        let _ = ComponentDiagramInputs { entities }.to_diagram_architecture(&mut result);

        assert_eq!(result.failures.len(), 1, "got: {:?}", result.failures);
        assert!(
            result.failures[0].contains("matches several entities differing only in letter case")
        );
    }

    #[test]
    fn reports_component_and_unit_differing_only_in_case() {
        for unit_first in [true, false] {
            let component = entity(
                "de.Foo",
                None,
                Some("de"),
                ComponentType::Component,
                Some("component"),
                Vec::new(),
            );
            let unit = entity(
                "de.foo",
                None,
                Some("de"),
                ComponentType::Component,
                Some("unit"),
                Vec::new(),
            );
            let mut entities = vec![entity(
                "de",
                None,
                None,
                ComponentType::Package,
                Some("SEooC"),
                Vec::new(),
            )];
            if unit_first {
                entities.extend([unit, component]);
            } else {
                entities.extend([component, unit]);
            }
            let mut result = ValidationResult::default();
            let _ = ComponentDiagramInputs { entities }.to_diagram_architecture(&mut result);

            let duplicates = result
                .failures
                .iter()
                .filter(|message| message.contains("is defined more than once"))
                .count();
            assert_eq!(duplicates, 1, "got: {:?}", result.failures);
        }
    }
}
