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

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use class_diagram::SourceLocation;
use class_parser::{
    ClassLikeKind, ClassUmlFile, ClassUmlTopLevel, Name, Namespace, Package, TypeDefinition,
};
use group_resolution::{NestedCandidate, TopLevelCandidate};
use resolver_traits::{DiagramSource, GroupResolveError};
use uid_normalization::{
    identity_name, strip_root_marker, DeclarationScope, IdentityKind, InternalScope,
};

use crate::class_resolver::ClassPumlResolverError;

type EntityKind = (&'static str, Vec<String>);

pub(super) fn is_grouping_container(stereotypes: &[String]) -> bool {
    stereotypes.iter().any(|stereotype| {
        stereotype.eq_ignore_ascii_case("seooc")
            || stereotype.eq_ignore_ascii_case("component")
            || stereotype.eq_ignore_ascii_case("unit")
    })
}

/// Per file, the scope each top-level declaration is reparented onto.
pub(super) fn discover(
    documents: &[DiagramSource<'_, ClassUmlFile>],
) -> Result<Vec<HashMap<String, InternalScope>>, GroupResolveError<ClassPumlResolverError>> {
    let mut collector = CandidateCollector::default();
    for (file_idx, document) in documents.iter().enumerate() {
        collector.file_idx = file_idx;
        let top_start = collector.top_level.len();
        let nested_start = collector.nested.len();
        for element in &document.document.elements {
            collector.collect_top_level(element);
        }
        collector.aggregate_container_member_ownership(top_start, nested_start);
    }

    let names: Vec<&str> = documents.iter().map(|document| document.name).collect();
    group_resolution::discover_implicit_parents_matching(
        &collector.top_level,
        &collector.nested,
        &names,
        CandidateKind::matches,
    )
    .map_err(|error| {
        GroupResolveError::in_file(
            names[error.file_idx()],
            ClassPumlResolverError::ImplicitParent(error),
        )
    })
}

/// Collects the declarations that may be reparented. Declarations the
/// declaration pass rejects are skipped; it reports them.
#[derive(Default)]
struct CandidateCollector {
    file_idx: usize,
    container_ancestors: Vec<InternalScope>,
    grouping_path: Vec<GroupingContainer>,
    top_level: Vec<TopLevelCandidate<CandidateKind>>,
    nested: Vec<NestedCandidate<CandidateKind>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct GroupingContainer {
    name: String,
    seooc: bool,
    component: bool,
    unit: bool,
}

#[derive(Clone)]
struct CandidateKind {
    declaration: EntityKind,
    grouping_path: Vec<GroupingContainer>,
    members: Vec<MemberOwnership>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct MemberOwnership {
    relative_id: String,
    declaration: EntityKind,
    grouping_path: Vec<GroupingContainer>,
}

impl CandidateKind {
    fn is_container(&self) -> bool {
        matches!(self.declaration.0, "namespace" | "package")
    }

    fn compatible_grouping(detail: &[GroupingContainer], overview: &[GroupingContainer]) -> bool {
        if detail.is_empty() {
            return true;
        }
        if overview.is_empty() {
            return false;
        }
        let (short, long) = if detail.len() <= overview.len() {
            (detail, overview)
        } else {
            (overview, detail)
        };
        long.ends_with(short)
    }

    fn matches(&self, other: &Self) -> bool {
        self.declaration == other.declaration
            && Self::compatible_grouping(&self.grouping_path, &other.grouping_path)
            && self.members.iter().all(|member| {
                other
                    .members
                    .iter()
                    .filter(|other| {
                        member.relative_id == other.relative_id
                            && member.declaration == other.declaration
                    })
                    .all(|other| {
                        Self::compatible_grouping(&member.grouping_path, &other.grouping_path)
                    })
            })
    }
}

/// What a declaration contributes as a reparenting candidate.
struct Decl<'a> {
    name: &'a Name,
    identity_kind: IdentityKind,
    kind: EntityKind,
    has_body: bool,
    grouping: bool,
    source_location: &'a SourceLocation,
}

impl CandidateCollector {
    fn enter_grouping(&mut self, name: &Name, stereotypes: &[String]) {
        if is_grouping_container(stereotypes) {
            self.grouping_path.push(GroupingContainer {
                name: InternalScope::from_path(&name.internal).id(),
                seooc: stereotypes
                    .iter()
                    .any(|value| value.eq_ignore_ascii_case("seooc")),
                component: stereotypes
                    .iter()
                    .any(|value| value.eq_ignore_ascii_case("component")),
                unit: stereotypes
                    .iter()
                    .any(|value| value.eq_ignore_ascii_case("unit")),
            });
        }
    }

    fn candidate_kind(&self, declaration: EntityKind) -> CandidateKind {
        CandidateKind {
            declaration,
            grouping_path: self.grouping_path.clone(),
            members: Vec::new(),
        }
    }

    /// Visits containers in the supplied half-open ranges, returning (id, reparenting anchor, kind).
    fn container_candidates_mut(
        &mut self,
        top_range: Range<usize>,
        nested_range: Range<usize>,
    ) -> impl Iterator<Item = (&str, &str, &mut CandidateKind)> {
        self.top_level[top_range]
            .iter_mut()
            .map(|entry| {
                (
                    entry.id.as_str(),
                    if entry.rooted { "" } else { entry.id.as_str() },
                    &mut entry.kind,
                )
            })
            .chain(
                self.nested[nested_range]
                    .iter_mut()
                    .map(|entry| (entry.id.as_str(), entry.root_id.as_str(), &mut entry.kind)),
            )
            .filter(|(_, _, kind)| kind.is_container())
    }

    /// Fills this declaration's candidates from its subtree without overwriting child candidates.
    fn complete_container_candidates(
        &mut self,
        top_range: Range<usize>,
        nested_range: Range<usize>,
    ) {
        // Children start after this declaration's candidates; no later sibling has been collected yet.
        let members: Vec<_> = self.nested[nested_range.end..]
            .iter()
            .filter(|entry| !entry.kind.is_container())
            .map(|entry| {
                (
                    entry.id.clone(),
                    entry.root_id.clone(),
                    entry.kind.declaration.clone(),
                    entry.kind.grouping_path.clone(),
                )
            })
            .collect();
        // Include top-level containers and synthesized qualified-path prefixes.
        for (id, root_id, kind) in self.container_candidates_mut(top_range, nested_range) {
            // The trailing dot matches whole path segments; member ids become relative to this container.
            let prefix = format!("{id}.");
            kind.members = members
                .iter()
                .filter(|(_, member_root, _, _)| member_root.as_str() == root_id)
                .filter_map(|(id, _, declaration, grouping_path)| {
                    id.strip_prefix(&prefix).map(|relative_id| MemberOwnership {
                        relative_id: relative_id.to_string(),
                        declaration: declaration.clone(),
                        grouping_path: grouping_path.clone(),
                    })
                })
                .collect();
        }
    }

    /// After file collection, unions members by (id, anchor, kind, grouping path) within this file.
    /// The start indices exclude earlier files; every original candidate keeps its own record.
    fn aggregate_container_member_ownership(&mut self, top_start: usize, nested_start: usize) {
        let candidates = self.top_level[top_start..]
            .iter()
            .map(|entry| {
                (
                    entry.id.as_str(),
                    if entry.rooted { "" } else { entry.id.as_str() },
                    &entry.kind,
                )
            })
            .chain(
                self.nested[nested_start..]
                    .iter()
                    .map(|entry| (entry.id.as_str(), entry.root_id.as_str(), &entry.kind)),
            );
        let mut containers = HashMap::new();
        for (id, root_id, kind) in candidates {
            if !kind.is_container() {
                continue;
            }
            let key = (
                id.to_string(),
                root_id.to_string(),
                kind.declaration.clone(),
                kind.grouping_path.clone(),
            );
            let (members, seen) = containers
                .entry(key)
                .or_insert_with(|| (Vec::new(), HashSet::new()));
            for member in &kind.members {
                if seen.insert(member) {
                    members.push(member);
                }
            }
        }
        let containers = containers
            .into_iter()
            .map(|(key, (members, _))| (key, members.into_iter().cloned().collect::<Vec<_>>()))
            .collect::<HashMap<_, _>>();
        for (id, root_id, kind) in self.container_candidates_mut(
            top_start..self.top_level.len(),
            nested_start..self.nested.len(),
        ) {
            let key = (
                id.to_string(),
                root_id.to_string(),
                kind.declaration.clone(),
                kind.grouping_path.clone(),
            );
            if let Some(members) = containers.get(&key) {
                kind.members = members.clone();
            }
        }
    }

    fn collect_top_level(&mut self, element: &ClassUmlTopLevel) {
        let root = DeclarationScope::default();
        match element {
            ClassUmlTopLevel::TypeAlias(_) => {}
            ClassUmlTopLevel::Type(element) => self.collect_type(element, &root, None),
            ClassUmlTopLevel::Namespace(ns) => self.collect_namespace(ns, &root, None),
            ClassUmlTopLevel::Package(pkg) => self.collect_package(pkg, &root, None),
        }
    }

    /// Records a declaration, top-level when `root_id` is `None`. Returns its
    /// scope and the id of the top-level declaration it hangs under.
    fn record(
        &mut self,
        decl: Decl<'_>,
        scope: &DeclarationScope,
        root_id: Option<&str>,
    ) -> Option<(DeclarationScope, String)> {
        let Decl {
            name,
            identity_kind,
            kind,
            has_body,
            grouping,
            source_location,
        } = decl;
        let text = identity_name(&name.internal, identity_kind).ok()?;
        let rooted = strip_root_marker(&text) != text;
        let mut declared = scope.declare(&text, name.alias.as_deref());
        if grouping {
            declared.id = scope.id.clone();
            return Some((declared, root_id.unwrap_or_default().to_string()));
        }
        let kind = self.candidate_kind(kind);
        let id = declared.id.id();

        let root = match root_id {
            None => {
                self.top_level.push(TopLevelCandidate {
                    id: id.clone(),
                    file_idx: self.file_idx,
                    kind,
                    has_body,
                    rooted,
                    source_location: source_location.clone(),
                });
                id
            }
            // an absolute name is not nested under its parent
            Some(_) if rooted => return None,
            Some(root) => {
                self.nested.push(NestedCandidate {
                    id,
                    own: InternalScope::from_path(&text).id(),
                    parent_scope: scope.id.clone(),
                    root_id: root.to_string(),
                    file_idx: self.file_idx,
                    kind,
                });
                root.to_string()
            }
        };
        Some((declared, root))
    }

    fn collect_type(
        &mut self,
        element: &TypeDefinition,
        scope: &DeclarationScope,
        root_id: Option<&str>,
    ) {
        let (declaration, kind, has_body) = match element {
            TypeDefinition::ClassLikeDef(def) => {
                let members = &def.members;
                let has_members = !(members.attributes.is_empty()
                    && members.methods.is_empty()
                    && members.type_aliases.is_empty());
                match &def.kind {
                    ClassLikeKind::Class {
                        is_abstract,
                        extends,
                        implements,
                    } => (
                        &def.declaration,
                        if *is_abstract {
                            "abstract class"
                        } else {
                            "class"
                        },
                        has_members || !(extends.is_empty() && implements.is_empty()),
                    ),
                    ClassLikeKind::Struct => (&def.declaration, "struct", has_members),
                    ClassLikeKind::Interface { extends } => (
                        &def.declaration,
                        "interface",
                        has_members || !extends.is_empty(),
                    ),
                }
            }
            TypeDefinition::EnumDef(def) => (&def.declaration, "enum", !def.items.is_empty()),
            // Entities are not model entities; the declaration pass skips them.
            TypeDefinition::EntityDef(_) => return,
        };
        let decl = Decl {
            name: &declaration.name,
            identity_kind: IdentityKind::ClassLike,
            kind: (kind, declaration.stereotypes.clone()),
            has_body,
            grouping: false,
            source_location: &declaration.source_location,
        };
        self.record(decl, scope, root_id);
    }

    fn collect_package(&mut self, pkg: &Package, scope: &DeclarationScope, root_id: Option<&str>) {
        let grouping = is_grouping_container(&pkg.stereotypes);
        let decl = Decl {
            name: &pkg.name,
            identity_kind: IdentityKind::Other,
            kind: ("package", Vec::new()),
            has_body: !(pkg.types.is_empty()
                && pkg.type_aliases.is_empty()
                && pkg.packages.is_empty()
                && pkg.relationships.is_empty()),
            grouping,
            source_location: &pkg.source_location,
        };
        self.collect_container(
            decl,
            &pkg.stereotypes,
            scope,
            root_id,
            |collector, declared, child_root| {
                for element in &pkg.types {
                    collector.collect_type(element, declared, child_root);
                }
                for sub in &pkg.packages {
                    collector.collect_package(sub, declared, child_root);
                }
            },
        );
    }

    fn collect_namespace(
        &mut self,
        ns: &Namespace,
        scope: &DeclarationScope,
        root_id: Option<&str>,
    ) {
        let grouping = is_grouping_container(&ns.stereotypes);
        let decl = Decl {
            name: &ns.name,
            identity_kind: IdentityKind::Other,
            kind: ("namespace", Vec::new()),
            has_body: !(ns.types.is_empty()
                && ns.type_aliases.is_empty()
                && ns.namespaces.is_empty()
                && ns.relationships.is_empty()),
            grouping,
            source_location: &ns.source_location,
        };
        self.collect_container(
            decl,
            &ns.stereotypes,
            scope,
            root_id,
            |collector, declared, child_root| {
                for element in &ns.types {
                    collector.collect_type(element, declared, child_root);
                }
                for sub in &ns.namespaces {
                    collector.collect_namespace(sub, declared, child_root);
                }
            },
        );
    }

    /// Records this declaration and its qualified-path candidates, then collects its subtree.
    fn collect_container(
        &mut self,
        decl: Decl<'_>,
        stereotypes: &[String],
        scope: &DeclarationScope,
        root_id: Option<&str>,
        collect_children: impl FnOnce(&mut Self, &DeclarationScope, Option<&str>),
    ) {
        let top_start = self.top_level.len();
        let nested_start = self.nested.len();
        let name = decl.name;
        let grouping = decl.grouping;
        let kind = decl.kind.clone();
        let rooted = identity_name(&name.internal, decl.identity_kind)
            .is_ok_and(|text| strip_root_marker(&text) != text);
        let root_id = if rooted && !grouping { None } else { root_id };
        let Some((declared, root)) = self.record(decl, scope, root_id) else {
            return;
        };
        // Rooted subtrees cannot inherit reparenting, even from an enclosing declaration with the same id.
        let root = if rooted && !grouping {
            String::new()
        } else {
            root
        };
        self.enter_grouping(name, stereotypes);
        let ancestors = std::mem::take(&mut self.container_ancestors);
        if grouping && !rooted {
            self.container_ancestors = ancestors.clone();
        } else if !grouping {
            let base = if rooted {
                InternalScope::default()
            } else {
                self.container_ancestors = ancestors.clone();
                if root_id.is_some() && self.container_ancestors.last() != Some(&scope.id) {
                    self.container_ancestors.push(scope.id.clone());
                }
                scope.id.clone()
            };
            let mut prefixes = Vec::new();
            let mut prefix = declared.id.clone();
            while prefix != base && !prefix.is_empty() {
                prefixes.push(prefix.clone());
                prefix = prefix.parent();
            }
            for prefix in prefixes.into_iter().rev() {
                for ancestor in &self.container_ancestors {
                    if prefix == declared.id && ancestor == &scope.id {
                        continue;
                    }
                    let id = prefix.id();
                    if let Some(own) = id.strip_prefix(&format!("{}.", ancestor.id())) {
                        self.nested.push(NestedCandidate {
                            id: id.clone(),
                            own: own.to_string(),
                            parent_scope: ancestor.clone(),
                            root_id: root.clone(),
                            file_idx: self.file_idx,
                            kind: self.candidate_kind(kind.clone()),
                        });
                    }
                }
                self.container_ancestors.push(prefix);
            }
        }
        let child_root = if grouping {
            root_id
        } else {
            Some(root.as_str())
        };
        // Freeze this declaration's candidate ranges before recursion appends child records.
        let top_range = top_start..self.top_level.len();
        let nested_range = nested_start..self.nested.len();
        collect_children(self, &declared, child_root);
        self.complete_container_candidates(top_range, nested_range);
        self.container_ancestors = ancestors;
        if grouping {
            self.grouping_path.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(name: &str, stereotypes: &[&str], packages: Vec<Package>) -> Package {
        Package {
            name: Name {
                internal: name.to_string(),
                alias: None,
            },
            stereotypes: stereotypes.iter().map(|value| value.to_string()).collect(),
            source_location: SourceLocation::new("test.puml", 1),
            types: Vec::new(),
            type_aliases: Vec::new(),
            relationships: Vec::new(),
            packages,
        }
    }

    fn package_parents(overview: Package, detail: Package) -> HashMap<String, InternalScope> {
        let mut collector = CandidateCollector::default();
        collector.collect_top_level(&ClassUmlTopLevel::Package(overview));
        collector.file_idx = 1;
        collector.collect_top_level(&ClassUmlTopLevel::Package(detail));
        assert!(collector
            .nested
            .iter()
            .all(|entry| entry.kind.declaration.0 == "package"));
        group_resolution::discover_implicit_parents_matching(
            &collector.top_level,
            &collector.nested,
            &["overview", "detail"],
            CandidateKind::matches,
        )
        .unwrap()
        .remove(1)
    }

    #[test]
    fn test_package_qualified_and_nested_parents() {
        let overview = package("a", &[], vec![package("b.c", &[], Vec::new())]);
        let detail = package("b", &[], vec![package("c", &[], Vec::new())]);
        let parents = package_parents(overview, detail);
        assert_eq!(parents.get("b"), Some(&InternalScope::from_path("a")));
    }

    #[test]
    fn test_package_ancestors_through_grouping() {
        for (wrapper, expected) in [("U", Some(InternalScope::from_path("a"))), ("::U", None)] {
            let overview = package(
                "a",
                &[],
                vec![package(
                    "b",
                    &[],
                    vec![package(
                        wrapper,
                        &["unit"],
                        vec![package("c.d", &[], Vec::new())],
                    )],
                )],
            );
            let detail = package("b.c", &[], vec![package("d", &[], Vec::new())]);
            let parents = package_parents(overview, detail);
            assert_eq!(parents.get("b.c"), expected.as_ref(), "{wrapper}");
        }
    }

    fn grouping_path(containers: &[(&str, &str)]) -> Vec<GroupingContainer> {
        containers
            .iter()
            .map(|(name, stereotype)| GroupingContainer {
                name: InternalScope::from_path(name).id(),
                seooc: stereotype.eq_ignore_ascii_case("seooc"),
                component: stereotype.eq_ignore_ascii_case("component"),
                unit: stereotype.eq_ignore_ascii_case("unit"),
            })
            .collect()
    }

    #[test]
    fn test_grouping_stereotypes() {
        for stereotype in ["seooc", "SEooC", "component", "COMPONENT", "unit", "UNIT"] {
            assert!(is_grouping_container(&[stereotype.to_string()]));
        }
        assert!(!is_grouping_container(&[]));
        assert!(!is_grouping_container(&["ordinary".to_string()]));
    }

    #[test]
    fn test_grouping_ownership_compatibility() {
        for stereotype in ["seooc", "component", "unit"] {
            let owner = grouping_path(&[("Owner", stereotype)]);
            let other = grouping_path(&[("Other", stereotype)]);
            assert!(CandidateKind::compatible_grouping(&[], &owner));
            assert!(!CandidateKind::compatible_grouping(&owner, &[]));
            assert!(!CandidateKind::compatible_grouping(&owner, &other));
        }
        assert!(CandidateKind::compatible_grouping(&[], &[]));
        for first in ["seooc", "component", "unit"] {
            for second in ["seooc", "component", "unit"] {
                assert_eq!(
                    CandidateKind::compatible_grouping(
                        &grouping_path(&[("Owner", first)]),
                        &grouping_path(&[("Owner", second)]),
                    ),
                    first == second,
                );
            }
        }
    }

    #[test]
    fn test_grouping_paths_allow_only_outer_omission() {
        let overview = grouping_path(&[("S", "seooc"), ("C", "component"), ("U", "unit")]);
        for detail in [
            grouping_path(&[("S", "SEooC"), ("C", "COMPONENT"), ("U", "UNIT")]),
            grouping_path(&[("C", "component"), ("U", "unit")]),
            grouping_path(&[("U", "unit")]),
        ] {
            assert!(CandidateKind::compatible_grouping(&detail, &overview));
            assert!(CandidateKind::compatible_grouping(&overview, &detail));
        }
        for detail in [
            grouping_path(&[("S", "seooc"), ("U", "unit")]),
            grouping_path(&[("T", "seooc"), ("C", "component"), ("U", "unit")]),
            grouping_path(&[("S", "seooc"), ("D", "component"), ("U", "unit")]),
            grouping_path(&[("S", "seooc"), ("C", "component"), ("V", "unit")]),
        ] {
            assert!(!CandidateKind::compatible_grouping(&detail, &overview));
        }
    }

    #[test]
    fn test_container_matching_checks_shared_member_ownership() {
        for stereotype in ["seooc", "component", "unit"] {
            let member =
                |relative_id: &str, kind: &'static str, owner: Option<&str>| MemberOwnership {
                    relative_id: relative_id.to_string(),
                    declaration: (kind, Vec::new()),
                    grouping_path: owner
                        .map(|name| grouping_path(&[(name, stereotype)]))
                        .unwrap_or_default(),
                };
            let container = |members| CandidateKind {
                declaration: ("namespace", Vec::new()),
                grouping_path: Vec::new(),
                members,
            };
            let overview = container(vec![member("sub.Worker", "class", Some("Owner"))]);
            for (owner, expected) in [(Some("Owner"), true), (Some("Other"), false), (None, true)] {
                let detail = container(vec![member("sub.Worker", "class", owner)]);
                assert_eq!(detail.matches(&overview), expected);
            }
            let detail = container(vec![member("sub.Worker", "class", Some("Owner"))]);
            assert!(!detail.matches(&container(vec![member("sub.Worker", "class", None)])));
            assert!(detail.matches(&container(vec![member("Other", "class", Some("Other"))])));
            assert!(detail.matches(&container(vec![member(
                "sub.Worker",
                "interface",
                Some("Other")
            )])));
            assert!(detail.matches(&container(Vec::new())));
            let mut wrong_kind = overview.clone();
            wrong_kind.declaration = ("package", Vec::new());
            assert!(!detail.matches(&wrong_kind));
        }
    }

    #[test]
    fn test_container_member_aggregation_preserves_order_and_ownership() {
        let member = |relative_id: &str, owner: &str| MemberOwnership {
            relative_id: relative_id.to_string(),
            declaration: ("class", Vec::new()),
            grouping_path: grouping_path(&[(owner, "unit")]),
        };
        let worker = member("Worker", "U");
        let target = member("Target", "U");
        let other_worker = member("Worker", "V");
        let kind = |members| CandidateKind {
            declaration: ("namespace", Vec::new()),
            grouping_path: Vec::new(),
            members,
        };
        let mut collector = CandidateCollector {
            top_level: vec![TopLevelCandidate {
                id: "p.impl".to_string(),
                file_idx: 0,
                kind: kind(vec![worker.clone(), worker.clone(), target.clone()]),
                has_body: true,
                rooted: false,
                source_location: SourceLocation::new("test.puml", 1),
            }],
            nested: vec![NestedCandidate {
                id: "p.impl".to_string(),
                own: "impl".to_string(),
                parent_scope: InternalScope::from_path("p"),
                root_id: "p.impl".to_string(),
                file_idx: 0,
                kind: kind(vec![other_worker.clone(), worker.clone(), target.clone()]),
            }],
            ..CandidateCollector::default()
        };

        collector.aggregate_container_member_ownership(0, 0);

        let expected = vec![worker, target, other_worker];
        assert!(collector.top_level[0].kind.members == expected);
        assert!(collector.nested[0].kind.members == expected);
    }
}
