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

//! Validation: compare the indexed Bazel build graph against the indexed
//! PlantUML component diagram.
//!
//! [`BazelComponentValidator`] performs a two-way set-difference between a
//! [`BazelArchitecture`] and a [`ComponentDiagramArchitecture`].

use crate::Finding;
use std::collections::{BTreeMap, BTreeSet};

use super::shared::best_string_suggestion;
use crate::models::{
    bazel_label_location, BazelArchitecture, ComponentDiagramArchitecture, LogicComponent,
};
use crate::results::{ErrorBuilder, ErrorCategory};
use crate::{Diagnostics, ValidationResult};

/// Run bazel-vs-component architecture validation using indexed inputs.
pub fn validate_bazel_component(
    bazel: &BazelArchitecture,
    diagram: &ComponentDiagramArchitecture,
) -> ValidationResult {
    BazelComponentValidator::new().run(bazel, diagram)
}

/// Compares a [`BazelArchitecture`] and a [`ComponentDiagramArchitecture`],
/// accumulating mismatches into [`ValidationResult`].
pub struct BazelComponentValidator {
    result: ValidationResult,
}

impl BazelComponentValidator {
    /// Create a new [`BazelComponentValidator`] from pre-built sets and already
    /// accumulated indexing result.
    pub fn new() -> Self {
        Self {
            result: ValidationResult::default(),
        }
    }

    /// Run the two-way set-difference comparison and return all accumulated
    /// result.
    ///
    pub fn run(
        mut self,
        bazel: &BazelArchitecture,
        diagram: &ComponentDiagramArchitecture,
    ) -> ValidationResult {
        append_debug_log(&mut self.result.diagnostics, bazel, diagram);
        self.check_entity_set(
            bazel,
            &bazel.seooc_set,
            &diagram.seooc_set,
            "package",
            "SEooC",
            "(top-level)",
        );
        self.check_entity_set(
            bazel,
            &bazel.comp_set,
            &diagram.comp_set,
            "component",
            "component",
            "(top-level)",
        );
        self.check_entity_set(
            bazel,
            &bazel.unit_set,
            &diagram.unit_set,
            "unit",
            "unit",
            "(no parent?)",
        );
        self.check_non_empty_composition(bazel);
        self.result
    }

    fn check_entity_set(
        &mut self,
        bazel: &BazelArchitecture,
        bazel_set: &BTreeMap<(String, Option<String>), String>,
        diagram_set: &BTreeMap<(String, Option<String>), LogicComponent>,
        display_type: &str,
        stereotype: &str,
        default_parent: &str,
    ) {
        // In Bazel but not in PlantUML -> MISSING.
        for (key, label) in bazel_set {
            if !bazel.is_unmatchable(key) && !diagram_set.contains_key(key) {
                let (name, parent) = key;
                let parent_str = Self::parent_display(parent, default_parent);
                let suggested_name = best_string_suggestion(
                    name,
                    diagram_set
                        .keys()
                        .filter(|(_, candidate_parent)| candidate_parent == parent)
                        .map(|(candidate_name, _)| candidate_name.as_str()),
                );
                self.result.add_failure(Self::format_missing(
                    display_type,
                    stereotype,
                    name,
                    &parent_str,
                    label,
                    suggested_name.as_deref(),
                ));
            }
        }

        // In PlantUML but not in Bazel -> EXTRA.
        for (key, entity) in diagram_set {
            if !bazel.is_unmatchable(key) && !bazel_set.contains_key(key) {
                let (name, parent) = key;
                let parent_str = Self::parent_display(parent, default_parent);
                let suggested_name = best_string_suggestion(
                    name,
                    bazel_set
                        .keys()
                        .filter(|(_, candidate_parent)| candidate_parent == parent)
                        .map(|(candidate_name, _)| candidate_name.as_str()),
                );
                self.result.add_failure(Self::format_extra(
                    display_type,
                    name,
                    &parent_str,
                    entity,
                    suggested_name.as_deref(),
                ));
            }
        }
    }

    fn parent_display(parent: &Option<String>, default_parent: &str) -> String {
        parent
            .as_ref()
            .map_or(default_parent.to_string(), |value| value.clone())
    }

    /// Verify every Bazel `dependable_element`/`component` target decomposes
    /// into at least one nested `component` or `unit`.
    ///
    /// A childless entry (both `units` and `components` empty in the
    /// architecture JSON) can silently agree with an equally childless
    /// PlantUML entity, so the set-difference checks above never flag it.
    /// This scans the Bazel side directly instead, since it reflects what is
    /// actually built.
    fn check_non_empty_composition(&mut self, bazel: &BazelArchitecture) {
        let mut parents_with_children: BTreeSet<String> = BTreeSet::new();
        for (_, parent) in bazel.comp_set.keys() {
            if let Some(parent) = parent {
                parents_with_children.insert(parent.clone());
            }
        }
        for (_, parent) in bazel.unit_set.keys() {
            if let Some(parent) = parent {
                parents_with_children.insert(parent.clone());
            }
        }

        for (key, label) in &bazel.seooc_set {
            let (name, _) = key;
            if !bazel.is_unmatchable(key) && !parents_with_children.contains(name) {
                self.result
                    .add_failure(Self::format_empty("dependable element", name, label));
            }
        }
        for (key, label) in &bazel.comp_set {
            let (name, parent) = key;
            let path = parent
                .as_ref()
                .map_or_else(|| name.clone(), |parent| format!("{parent}.{name}"));
            if !bazel.is_unmatchable(key) && !parents_with_children.contains(&path) {
                self.result
                    .add_failure(Self::format_empty("component", name, label));
            }
        }
    }

    fn format_empty(display_type: &str, name: &str, label: &str) -> Finding {
        ErrorBuilder::new("bazel-component.empty-composition")
            .category(ErrorCategory::Design)
            .title(format!("Empty {display_type} in Bazel build graph"))
            .field("name", format!("\"{name}\""))
            .field("bazel label", label)
            .at_all(&bazel_label_location(label))
            .fix(format!(
                "a {display_type} must decompose into at least one nested unit or component; add one or remove the empty {display_type}"
            ))
            .build()
    }

    fn format_missing(
        display_type: &str,
        stereotype: &str,
        name: &str,
        parent_str: &str,
        label: &str,
        suggested_name: Option<&str>,
    ) -> Finding {
        let error = ErrorBuilder::new("bazel-component.missing-in-diagram")
            .category(ErrorCategory::Naming)
            .title(format!(
                "{display_type} \"{name}\" from Bazel not found in the PlantUML component diagram"
            ))
            .field("name", format!("\"{name}\""))
            .field("parent", parent_str)
            .field("stereotype", format!("<<{stereotype}>>"))
            .field("bazel label", label)
            .at_all(&bazel_label_location(label));

        let error = if let Some(suggested_name) = suggested_name {
            error.suggest(name, Some(display_type), suggested_name)
        } else {
            error
        };

        error
            .fix(format!(
                "add {display_type} \"{name}\" with stereotype <<{stereotype}>> in the PlantUML component diagram, or remove it from Bazel"
            ))
            .build()
    }

    fn format_extra(
        entity_type: &str,
        name: &str,
        parent_str: &str,
        entity: &LogicComponent,
        suggested_name: Option<&str>,
    ) -> Finding {
        let (source_file, source_line) = entity.source_location.display();

        let error = ErrorBuilder::new("bazel-component.missing-in-bazel")
            .category(ErrorCategory::Naming)
            .at(&entity.source_location)
            .title(format!(
                "{entity_type} \"{name}\" from the PlantUML component diagram not found in Bazel"
            ))
            .field("name", format!("\"{name}\""))
            .field("parent", parent_str)
            .field("component source file", format!("\"{source_file}\""))
            .field("component source line", source_line.to_string());

        let error = if let Some(suggested_name) = suggested_name {
            error.suggest(name, Some(entity_type), suggested_name)
        } else {
            error
        };

        error
            .fix(format!(
                "add the corresponding Bazel {entity_type} definition for \"{name}\", or remove it from the PlantUML component diagram"
            ))
            .build()
    }
}

fn append_debug_log(
    diagnostics: &mut Diagnostics,
    bazel: &BazelArchitecture,
    diagram: &ComponentDiagramArchitecture,
) {
    diagnostics.debug(|| format!("Found {} total diagram entities", diagram.entities.len()));
    for entity in &diagram.entities {
        diagnostics.debug(|| {
            format!(
                "Entity: id={:?}, alias={:?}, stereotype={:?}",
                entity.id, entity.alias, entity.stereotype
            )
        });
    }
    diagnostics.debug(|| {
        format!(
            "Filtered to {} SEooC packages, {} components and {} units",
            diagram.seooc_set.len(),
            diagram.comp_set.len(),
            diagram.unit_set.len()
        )
    });
    diagnostics.debug(|| "PlantUML SEooC set:".to_string());
    for key in diagram.seooc_set.keys() {
        diagnostics.debug(|| format!("  {:?}", key));
    }
    diagnostics.debug(|| "PlantUML component set:".to_string());
    for key in diagram.comp_set.keys() {
        diagnostics.debug(|| format!("  {:?}", key));
    }
    diagnostics.debug(|| "PlantUML unit set:".to_string());
    for key in diagram.unit_set.keys() {
        diagnostics.debug(|| format!("  {:?}", key));
    }
    diagnostics.debug(|| "Bazel SEooC set:".to_string());
    for (key, label) in &bazel.seooc_set {
        diagnostics.debug(|| format!("  {:?} -> {}", key, label));
    }
    diagnostics.debug(|| "Bazel component set:".to_string());
    for (key, label) in &bazel.comp_set {
        diagnostics.debug(|| format!("  {:?} -> {}", key, label));
    }
    diagnostics.debug(|| "Bazel unit set:".to_string());
    for (key, label) in &bazel.unit_set {
        diagnostics.debug(|| format!("  {:?} -> {}", key, label));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        BazelEntityRef, BazelInput, BazelInputEntry, ComponentDiagramInputs, ComponentType,
        LogicComponent,
    };
    use crate::validators::fixtures::dummy_source_location;
    use std::collections::BTreeMap;

    fn entity_ref(label: &str) -> BazelEntityRef {
        let design_name = label.rsplit_once(':').map(|(_, n)| n).unwrap_or(label);
        BazelEntityRef {
            label: label.to_string(),
            design_name: design_name.to_string(),
        }
    }

    fn make_arch(entries: Vec<(&str, Vec<&str>, Vec<&str>)>) -> BazelInput {
        let mut components = BTreeMap::new();
        for (label, units, nested) in entries {
            components.insert(
                label.to_string(),
                BazelInputEntry {
                    design_name: entity_ref(label).design_name,
                    units: units.into_iter().map(entity_ref).collect(),
                    components: nested.into_iter().map(entity_ref).collect(),
                },
            );
        }
        BazelInput { components }
    }

    fn entity(id: &str, parent_id: Option<&str>, stereotype: Option<&str>) -> LogicComponent {
        let element_type = if stereotype == Some("SEooC") {
            ComponentType::Package
        } else {
            ComponentType::Component
        };
        let name = id.rsplit('.').next().unwrap_or(id);

        LogicComponent {
            id: id.to_string(),
            name: Some(name.to_string()),
            alias: None,
            parent_id: parent_id.map(|s| s.to_string()),
            element_type,
            stereotype: stereotype.map(|s| s.to_string()),
            relations: Vec::new(),
            source_location: dummy_source_location(),
        }
    }

    fn diagram(entities: Vec<LogicComponent>) -> ComponentDiagramInputs {
        ComponentDiagramInputs { entities }
    }

    fn run_arch_validation(
        arch: &BazelInput,
        diagram: &ComponentDiagramInputs,
    ) -> ValidationResult {
        let mut result = ValidationResult::default();
        let bazel = arch.to_bazel_architecture(&mut result);
        let diag = diagram.to_diagram_architecture(&mut result);
        result.merge(validate_bazel_component(&bazel, &diag));
        result
    }

    #[test]
    fn test_component_and_unit_match() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            ("@//pkg:comp_a", vec!["@//pkg/u1:unit_1"], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.comp_a", Some("my_de"), Some("component")),
            entity("my_de.comp_a.unit_1", Some("my_de.comp_a"), Some("unit")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(errs.is_empty(), "Expected pass, got: {:?}", errs.failures);
    }

    #[test]
    fn test_seooc_package_matches_dependable_element() {
        let arch = make_arch(vec![
            (
                "safety_software_seooc_example",
                vec![],
                vec!["@//bazel/rules/rules_score/examples/seooc:component_example"],
            ),
            (
                "@//bazel/rules/rules_score/examples/seooc:component_example",
                vec![
                    "@//bazel/rules/rules_score/examples/seooc/unit_1:unit_1",
                    "@//bazel/rules/rules_score/examples/seooc/unit_2:unit_2",
                ],
                vec![],
            ),
        ]);
        let diagram = diagram(vec![
            entity("safety_software_seooc_example", None, Some("SEooC")),
            entity(
                "safety_software_seooc_example.component_example",
                Some("safety_software_seooc_example"),
                Some("component"),
            ),
            entity(
                "safety_software_seooc_example.component_example.unit_1",
                Some("safety_software_seooc_example.component_example"),
                Some("unit"),
            ),
            entity(
                "safety_software_seooc_example.component_example.unit_2",
                Some("safety_software_seooc_example.component_example"),
                Some("unit"),
            ),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(errs.is_empty(), "Expected pass, got: {:?}", errs.failures);
    }

    #[test]
    fn test_units_with_unique_names() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            (
                "@//pkg:comp_a",
                vec!["@//pkg/u1:unit_1", "@//pkg/u2:unit_2"],
                vec![],
            ),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.comp_a", Some("my_de"), Some("component")),
            entity("my_de.comp_a.unit_1", Some("my_de.comp_a"), Some("unit")),
            entity("my_de.comp_a.unit_2", Some("my_de.comp_a"), Some("unit")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(errs.is_empty(), "Expected pass, got: {:?}", errs.failures);
    }

    #[test]
    fn test_missing_unit_detected() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            (
                "@//pkg:comp_a",
                vec!["@//pkg/u1:unit_1", "@//pkg/u2:unit_2"],
                vec![],
            ),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.comp_a", Some("my_de"), Some("component")),
            entity("my_de.comp_a.unit_1", Some("my_de.comp_a"), Some("unit")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(!errs.is_empty());
        assert!(errs.failures.iter().any(|m| {
            m.contains("Unit \"unit_2\" from Bazel not found in the PlantUML component diagram.")
        }));
    }

    #[test]
    fn test_same_short_name_different_packages_one_child() {
        let arch = make_arch(vec![
            ("de", vec![], vec!["@//pkg1:comp_a"]),
            ("@//pkg1:comp_a", vec![], vec![]),
            ("@//pkg2:comp_a", vec![], vec![]),
        ]);
        let errs = run_arch_validation(&arch, &diagram(vec![]));
        let _ = errs;
    }

    fn named_ref(label: &str, design_name: &str) -> BazelEntityRef {
        BazelEntityRef {
            label: label.to_string(),
            design_name: design_name.to_string(),
        }
    }

    fn entry(
        design_name: &str,
        units: Vec<BazelEntityRef>,
        components: Vec<BazelEntityRef>,
    ) -> BazelInputEntry {
        BazelInputEntry {
            design_name: design_name.to_string(),
            units,
            components,
        }
    }

    #[test]
    fn test_same_named_components_with_distinct_design_names_match() {
        let mut components = BTreeMap::new();
        components.insert(
            "my_de".to_string(),
            entry(
                "my_de",
                vec![],
                vec![
                    named_ref("@//a:dup", "dup_a"),
                    named_ref("@//b:dup", "dup_b"),
                ],
            ),
        );
        components.insert(
            "@//a:dup".to_string(),
            entry("dup_a", vec![named_ref("@//a/u:unit_1", "unit_1")], vec![]),
        );
        components.insert(
            "@//b:dup".to_string(),
            entry("dup_b", vec![named_ref("@//b/u:unit_1", "unit_1")], vec![]),
        );
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.dup_a", Some("my_de"), Some("component")),
            entity("my_de.dup_a.unit_1", Some("my_de.dup_a"), Some("unit")),
            entity("my_de.dup_b", Some("my_de"), Some("component")),
            entity("my_de.dup_b.unit_1", Some("my_de.dup_b"), Some("unit")),
        ]);
        let errs = run_arch_validation(&BazelInput { components }, &diagram);
        assert!(errs.is_empty(), "Expected pass, got: {:?}", errs.failures);
    }

    #[test]
    fn test_same_named_components_with_identical_design_names_collide() {
        let mut components = BTreeMap::new();
        components.insert(
            "my_de".to_string(),
            entry(
                "my_de",
                vec![],
                vec![named_ref("@//a:dup", "dup"), named_ref("@//b:dup", "dup")],
            ),
        );
        components.insert(
            "@//a:dup".to_string(),
            entry("dup", vec![named_ref("@//a/u:unit_1", "unit_1")], vec![]),
        );
        components.insert(
            "@//b:dup".to_string(),
            entry("dup", vec![named_ref("@//b/u:unit_2", "unit_2")], vec![]),
        );
        let mut result = ValidationResult::default();
        let _ = BazelInput { components }.to_bazel_architecture(&mut result);
        assert!(
            result
                .failures
                .iter()
                .any(|m| m.contains("Component \"dup\" is defined more than once in Bazel.")),
            "Expected duplicate component error, got: {:?}",
            result.failures
        );
    }

    #[test]
    fn test_nested_same_names_match_full_paths_with_distinct_or_shared_targets() {
        for shared in [false, true] {
            let mut components = BTreeMap::new();
            components.insert(
                "@//:seooc".to_string(),
                entry(
                    "seooc",
                    vec![],
                    vec![named_ref("@//:a", "a"), named_ref("@//:b", "b")],
                ),
            );
            let mut entities = vec![entity("seooc", None, Some("SEooC"))];
            for (name, parent_label, own_x_label) in
                [("a", "@//:a", "@//:x_for_A"), ("b", "@//:b", "@//:x_for_B")]
            {
                let x_label = if shared { "@//:shared_x" } else { own_x_label };
                components.insert(
                    parent_label.to_string(),
                    entry(name, vec![], vec![named_ref(x_label, "component_x")]),
                );
                components.insert(
                    x_label.to_string(),
                    entry(
                        "component_x",
                        vec![named_ref("@//:unit_target", "unit_1")],
                        vec![],
                    ),
                );
                let parent_path = format!("seooc.{name}");
                let x_path = format!("{parent_path}.component_x");
                entities.push(entity(&parent_path, Some("seooc"), Some("component")));
                entities.push(entity(&x_path, Some(&parent_path), Some("component")));
                entities.push(entity(
                    &format!("{x_path}.unit_1"),
                    Some(&x_path),
                    Some("unit"),
                ));
            }
            let arch = BazelInput { components };
            let errs = run_arch_validation(&arch, &diagram(entities));
            assert!(errs.is_empty(), "shared={shared}: {:?}", errs.failures);
            let indexed = arch.to_bazel_architecture(&mut ValidationResult::default());
            assert_eq!(indexed.unit_set.len(), 2);
            assert!(indexed.unit_set.contains_key(&(
                "unit_1".to_string(),
                Some("seooc.a.component_x".to_string()),
            )));
            assert!(indexed.unit_set.contains_key(&(
                "unit_1".to_string(),
                Some("seooc.b.component_x".to_string()),
            )));
        }
    }

    #[test]
    fn test_duplicate_components_do_not_cascade_into_descendant_mismatches() {
        let components = BTreeMap::from([
            (
                "@//:seooc".to_string(),
                entry(
                    "seooc",
                    vec![],
                    vec![
                        named_ref("@//:x_for_A", "component_x"),
                        named_ref("@//:x_for_B", "component_x"),
                    ],
                ),
            ),
            (
                "@//:x_for_A".to_string(),
                entry(
                    "component_x",
                    vec![named_ref("@//:unit_target", "unit_1")],
                    vec![],
                ),
            ),
            (
                "@//:x_for_B".to_string(),
                entry(
                    "component_x",
                    vec![named_ref("@//:other_unit", "unit_2")],
                    vec![],
                ),
            ),
        ]);
        let diagram = diagram(vec![
            entity("seooc", None, Some("SEooC")),
            entity("seooc.component_x", Some("seooc"), Some("component")),
            entity(
                "seooc.component_x.unit_1",
                Some("seooc.component_x"),
                Some("unit"),
            ),
        ]);
        let errs = run_arch_validation(&BazelInput { components }, &diagram);
        assert_eq!(errs.failures.len(), 1, "{:?}", errs.failures);
        assert!(errs.failures[0].contains("Component \"component_x\""));
    }

    #[test]
    fn test_empty_component_is_not_hidden_by_same_name_in_another_branch() {
        let arch = make_arch(vec![
            ("@//:seooc", vec![], vec!["@//:a", "@//:b"]),
            ("@//:a", vec![], vec!["@//a:x"]),
            ("@//:b", vec![], vec!["@//b:x"]),
            ("@//a:x", vec!["@//:unit_1"], vec![]),
            ("@//b:x", vec![], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("seooc", None, Some("SEooC")),
            entity("seooc.a", Some("seooc"), Some("component")),
            entity("seooc.b", Some("seooc"), Some("component")),
            entity("seooc.a.x", Some("seooc.a"), Some("component")),
            entity("seooc.b.x", Some("seooc.b"), Some("component")),
            entity("seooc.a.x.unit_1", Some("seooc.a.x"), Some("unit")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert_eq!(errs.failures.len(), 1, "{:?}", errs.failures);
        assert!(errs.failures[0].contains("Empty component"));
        assert!(errs.failures[0].contains("@//b:x"));
    }

    #[test]
    fn test_units_keyed_by_parent_design_name() {
        let mut components = BTreeMap::new();
        components.insert(
            "my_de".to_string(),
            entry(
                "my_de",
                vec![],
                vec![named_ref("@//pkg:comp_a", "renamed_comp")],
            ),
        );
        components.insert(
            "@//pkg:comp_a".to_string(),
            entry(
                "renamed_comp",
                vec![named_ref("@//pkg/u1:unit_1", "unit_1")],
                vec![],
            ),
        );
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.renamed_comp", Some("my_de"), Some("component")),
            entity(
                "my_de.renamed_comp.unit_1",
                Some("my_de.renamed_comp"),
                Some("unit"),
            ),
        ]);
        let errs = run_arch_validation(&BazelInput { components }, &diagram);
        assert!(errs.is_empty(), "Expected pass, got: {:?}", errs.failures);
    }

    #[test]
    fn test_missing_seooc_error_mentions_seooc_stereotype() {
        let arch = make_arch(vec![("my_de", vec![], vec![])]);
        let errs = run_arch_validation(&arch, &diagram(vec![]));
        assert!(!errs.is_empty());
        let msg = &errs.failures[0];
        assert!(
            msg.contains("SEooC"),
            "Expected error to mention SEooC stereotype, got: {msg}"
        );
    }

    #[test]
    fn test_extra_component_in_plantuml_detected() {
        let arch = make_arch(vec![("my_de", vec![], vec![])]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.extra_comp", Some("my_de"), Some("component")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(!errs.is_empty());
        assert!(
            errs.failures.iter().any(|m| m.contains(
                "Component \"extra_comp\" from the PlantUML component diagram not found in Bazel."
            )),
            "Expected extra component error, got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_extra_unit_in_plantuml_detected() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            ("@//pkg:comp_a", vec![], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.comp_a", Some("my_de"), Some("component")),
            entity(
                "my_de.comp_a.extra_unit",
                Some("my_de.comp_a"),
                Some("unit"),
            ),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(!errs.is_empty());
        assert!(
            errs.failures.iter().any(|m| m.contains(
                "Unit \"extra_unit\" from the PlantUML component diagram not found in Bazel."
            )),
            "Expected extra unit error, got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_component_with_wrong_stereotype_rejected() {
        let arch = make_arch(vec![("my_de", vec![], vec![])]);
        let diagram = diagram(vec![entity("my_de", None, Some("component"))]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(
            !errs.is_empty(),
            "<<component>> should not satisfy <<SEooC>> requirement"
        );
        assert!(
            errs.failures.iter().any(|m| m.contains(
                "Package \"my_de\" from Bazel not found in the PlantUML component diagram."
            )),
            "Expected missing package error, got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_seooc_where_component_expected_rejected() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            ("@//pkg:comp_a", vec![], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.comp_a", Some("my_de"), Some("SEooC")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(
            !errs.is_empty(),
            "<<SEooC>> should not satisfy <<component>> requirement"
        );
        assert!(
            errs.failures.iter().any(|m| m.contains(
                "Component \"comp_a\" from Bazel not found in the PlantUML component diagram."
            )),
            "Expected missing component error, got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_empty_diagram_reports_all_missing() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            ("@//pkg:comp_a", vec!["@//pkg/u1:unit_1"], vec![]),
        ]);
        let errs = run_arch_validation(&arch, &diagram(vec![]));
        assert_eq!(
            errs.failures.len(),
            3,
            "Expected 3 errors (seooc + comp + unit), got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_case_insensitive_matching() {
        let arch = make_arch(vec![
            ("My_DE", vec![], vec!["@//pkg:Comp_A"]),
            ("@//pkg:Comp_A", vec!["@//pkg/u1:Unit_1"], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("MY_DE", None, Some("SEooC")),
            entity("MY_DE.COMP_A", Some("MY_DE"), Some("component")),
            entity("MY_DE.COMP_A.UNIT_1", Some("MY_DE.COMP_A"), Some("unit")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(errs.is_empty(), "Expected pass, got: {:?}", errs.failures);
    }

    #[test]
    fn test_unit_name_differs_from_bazel_target() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            ("@//pkg:comp_a", vec!["@//pkg/u1:unit_1"], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.comp_a", Some("my_de"), Some("component")),
            entity("my_de.comp_a.first", Some("my_de.comp_a"), Some("unit")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(
            errs.failures.iter().any(|m| m.contains(
                "Unit \"unit_1\" from Bazel not found in the PlantUML component diagram."
            )),
            "Expected missing unit error, got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_empty_component_detected() {
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:comp_a"]),
            ("@//pkg:comp_a", vec![], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.comp_a", Some("my_de"), Some("component")),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(
            errs.failures.iter().any(|m| m.contains("Empty component")),
            "Expected empty component error, got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_empty_dependable_element_detected() {
        let arch = make_arch(vec![("my_de", vec![], vec![])]);
        let diagram = diagram(vec![entity("my_de", None, Some("SEooC"))]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(
            errs.failures
                .iter()
                .any(|m| m.contains("Empty dependable element")),
            "Expected empty dependable element error, got: {:?}",
            errs.failures
        );
    }

    #[test]
    fn test_component_with_nested_component_not_flagged_empty() {
        // "bindings" has no direct units but decomposes into a nested
        // component ("lola_component") - it must not be reported as empty.
        let arch = make_arch(vec![
            ("my_de", vec![], vec!["@//pkg:bindings"]),
            ("@//pkg:bindings", vec![], vec!["@//pkg:lola_component"]),
            ("@//pkg:lola_component", vec!["@//pkg/u1:unit_1"], vec![]),
        ]);
        let diagram = diagram(vec![
            entity("my_de", None, Some("SEooC")),
            entity("my_de.bindings", Some("my_de"), Some("component")),
            entity(
                "my_de.bindings.lola_component",
                Some("my_de.bindings"),
                Some("component"),
            ),
            entity(
                "my_de.bindings.lola_component.unit_1",
                Some("my_de.bindings.lola_component"),
                Some("unit"),
            ),
        ]);
        let errs = run_arch_validation(&arch, &diagram);
        assert!(errs.is_empty(), "Expected pass, got: {:?}", errs.failures);
    }
}
