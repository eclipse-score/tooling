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
use std::collections::HashMap;
use std::rc::Rc;

use class_diagram::Visibility as ResolverVisibility;
use class_diagram::*;
use class_parser::Visibility as ParserVisibility;
use class_parser::{
    Attribute, ClassLikeDef, ClassLikeKind, ClassUmlFile, ClassUmlTopLevel, EnumDef, EnumValue,
    Method as ParserMethod, Name, Namespace, Package, Param as ParserParam,
    Relationship as ParserRelationship, TypeAlias as ParserTypeAlias, TypeDefinition,
};
use diagnostics::{Failure, Finding, ToFinding, ToolError};
use group_resolution::{unique_peer_match, ImplicitParentError};
use parser_core::common_ast::Arrow;
use resolver_traits::{DiagramResolver, DiagramSource, GroupResolveError};
use thiserror::Error;
use uid_normalization::{
    identity_name, is_identifier_path, leaf_key, strip_root_marker, DeclarationScope, IdentityKind,
    InternalScope, Resolution,
};

use crate::implicit_parents;

#[derive(Debug, Error)]
pub enum ClassPumlResolverError {
    #[error("Class Resolver: Unresolved reference: {reference}")]
    UnresolvedReference {
        reference: String,
        source_location: SourceLocation,
    },

    #[error(
        "Class Resolver: {reference} is the name of an element declared with alias {alias}; \
         refer to it by the alias"
    )]
    NameOfAliasedElement {
        reference: String,
        alias: String,
        source_location: SourceLocation,
    },

    #[error("Duplicate entity id: {entity_id} (line {line})", line = source_location.line)]
    DuplicateEntity {
        entity_id: String,
        source_location: SourceLocation,
    },

    #[error("Duplicate alias: {alias} (line {line})", line = source_location.line)]
    DuplicateAlias {
        alias: String,
        source_location: SourceLocation,
    },

    #[error(
        "Invalid identifier: {name}{location}: {reason}",
        location = source_location
            .as_ref()
            .map(|location| format!(" (line {})", location.line))
            .unwrap_or_default()
    )]
    InvalidIdentifier {
        name: String,
        reason: String,
        source_location: Option<SourceLocation>,
    },

    #[error("Ambiguous reference: {reference} -> {candidates}", candidates = candidates.join(", "))]
    AmbiguousReference {
        reference: String,
        candidates: Vec<String>,
        source_location: SourceLocation,
    },

    #[error("Unknown entity type: {entity_type}")]
    UnknownEntityType { entity_type: String },

    #[error("Invalid relationship: {from} -> {to}: {reason}")]
    InvalidRelationship {
        from: String,
        to: String,
        reason: String,
        source_location: SourceLocation,
    },

    #[error("Circular inheritance detected: {cycle}")]
    CircularInheritance { cycle: String },

    #[error("Invalid visibility modifier: {modifier}")]
    InvalidVisibility { modifier: String },

    #[error("Parse error: {message}")]
    ParseError { message: String },

    #[error("Class Resolver: {0}")]
    ImplicitParent(#[from] ImplicitParentError),

    #[error(
        "Class Resolver: CrossFileRelationSource: {reference} (line {line}) is not declared \
         in the file that writes the relationship",
        line = source_location.line
    )]
    CrossFileRelationSource {
        reference: String,
        source_location: SourceLocation,
    },

    #[error("Class Resolver: {0}")]
    Internal(String),
}

impl ToFinding for ClassPumlResolverError {
    fn to_finding(&self) -> Finding {
        let (rule, location) = match self {
            Self::UnresolvedReference {
                source_location, ..
            } => ("class-resolver.unresolved-reference", Some(source_location)),
            Self::NameOfAliasedElement {
                source_location, ..
            } => (
                "class-resolver.name-of-aliased-element",
                Some(source_location),
            ),
            Self::DuplicateEntity {
                source_location, ..
            } => ("class-resolver.duplicate-entity", Some(source_location)),
            Self::DuplicateAlias {
                source_location, ..
            } => ("class-resolver.duplicate-alias", Some(source_location)),
            Self::InvalidIdentifier {
                source_location, ..
            } => (
                "class-resolver.invalid-identifier",
                source_location.as_ref(),
            ),
            Self::AmbiguousReference {
                source_location, ..
            } => ("class-resolver.ambiguous-reference", Some(source_location)),
            Self::UnknownEntityType { .. } => ("class-resolver.unknown-entity-type", None),
            Self::InvalidRelationship {
                source_location, ..
            } => ("class-resolver.invalid-relationship", Some(source_location)),
            Self::CircularInheritance { .. } => ("class-resolver.circular-inheritance", None),
            Self::InvalidVisibility { .. } => ("class-resolver.invalid-visibility", None),
            Self::ParseError { .. } => ("class-resolver.parse-error", None),
            Self::ImplicitParent(error) => (error.rule(), Some(error.source_location())),
            Self::CrossFileRelationSource {
                source_location, ..
            } => (
                "class-resolver.cross-file-relation-source",
                Some(source_location),
            ),
            Self::Internal(_) => ("class-resolver.internal", None),
        };
        Finding::new(rule, self.to_string()).at_all(location)
    }

    fn to_failure(&self) -> Failure {
        match self {
            Self::Internal(_) => ToolError::Internal(self.to_string()).into(),
            _ => self.to_finding().into(),
        }
    }
}

/// An entity as Rule C sees it.
#[derive(Clone)]
struct Declared {
    id: String,
    line: u32,
}

/// Declarations of one file, by reference path.
struct ReferenceTable {
    declared: HashMap<String, Declared>,
    name_map: HashMap<String, Vec<String>>,
}

impl ReferenceTable {
    /// Rule C at the root; the id `raw` resolves to.
    fn resolve(&self, raw: &str) -> Option<String> {
        let exists = |path: &str| self.declared.contains_key(path);
        let leaves = |leaf: &str| self.name_map.get(leaf).cloned().unwrap_or_default();
        let resolution = uid_normalization::resolve_reference(
            &InternalScope::default(),
            raw,
            exists,
            exists,
            leaves,
        );
        match resolution {
            Resolution::Resolved(path) => Some(self.declared[&path].id.clone()),
            _ => None,
        }
    }
}

/// A relationship endpoint and whether its file declares it.
struct Endpoint {
    id: String,
    local: bool,
}

pub struct ClassResolver {
    pub logic: ClassDiagram,
    // reference path -> declaration; also the reference existence check
    declared: HashMap<String, Declared>,
    // entity leaf (last reference segment) -> every reference path registered under it
    name_map: HashMap<String, Vec<String>>,
    identity_scopes: HashMap<String, DeclarationScope>,
    // reference path of every package and namespace -> its id path
    scopes: HashMap<String, String>,
    // id path of every aliased entity, package and namespace -> its alias
    aliased: HashMap<String, String>,
    // id of a top-level declaration -> scope it is reparented onto (group)
    implicit_parents: HashMap<String, InternalScope>,
    // other files of the group
    peers: Vec<Rc<ReferenceTable>>,
}

impl Default for ClassResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl ClassResolver {
    pub fn new() -> Self {
        Self {
            logic: ClassDiagram {
                source: None,
                name: String::new(),
                entities: Vec::new(),
                free_functions: Vec::new(),
                namespace_type_aliases: Vec::new(),
            },
            declared: HashMap::new(),
            name_map: HashMap::new(),
            identity_scopes: HashMap::new(),
            scopes: HashMap::new(),
            aliased: HashMap::new(),
            implicit_parents: HashMap::new(),
            peers: Vec::new(),
        }
    }

    fn analyze(&mut self, file: &ClassUmlFile) -> Result<(), ClassPumlResolverError> {
        self.declare_entities(file)?;
        self.resolve_relations(file)
    }

    fn declare_entities(&mut self, file: &ClassUmlFile) -> Result<(), ClassPumlResolverError> {
        let root = DeclarationScope::default();

        for elem in &file.elements {
            self.process_top_level(elem, &root)?;
        }

        Ok(())
    }

    fn resolve_relations(&mut self, file: &ClassUmlFile) -> Result<(), ClassPumlResolverError> {
        let root = DeclarationScope::default();

        for rel in &file.relationships {
            self.process_relationship(rel, &root)?;
        }

        for elem in &file.elements {
            self.process_declared_relations_top_level(elem, &root)?;
        }

        Ok(())
    }

    fn reference_table(&self) -> ReferenceTable {
        ReferenceTable {
            declared: self.declared.clone(),
            name_map: self.name_map.clone(),
        }
    }

    pub fn result(self) -> ClassDiagram {
        self.logic
    }

    fn map_visibility(v: ParserVisibility) -> ResolverVisibility {
        match v {
            ParserVisibility::Public => ResolverVisibility::Public,
            ParserVisibility::Private => ResolverVisibility::Private,
            ParserVisibility::Protected => ResolverVisibility::Protected,
            ParserVisibility::Package => ResolverVisibility::Private,
        }
    }

    /// Scope of the declaration `name` under `scope`, and its identity text
    /// (Rule A'): the name decides the id, the alias only the reference path.
    /// A top-level declaration of a group may be reparented; only its id path
    /// moves.
    fn declare(
        &self,
        name: &Name,
        kind: IdentityKind,
        scope: &DeclarationScope,
        source_location: Option<&SourceLocation>,
    ) -> Result<(DeclarationScope, String), ClassPumlResolverError> {
        let text = Self::identity(name, kind, source_location)?;
        let mut declared = scope.declare(&text, name.alias.as_deref());
        if scope.id.is_empty() && strip_root_marker(&text) == text {
            if let Some(parent) = self.implicit_parents.get(&declared.id.id()) {
                declared.id = parent.child(&declared.id.id());
            }
        }
        Ok((declared, text))
    }

    fn identity(
        name: &Name,
        kind: IdentityKind,
        source_location: Option<&SourceLocation>,
    ) -> Result<String, ClassPumlResolverError> {
        identity_name(&name.internal, kind).map_err(|error| {
            ClassPumlResolverError::InvalidIdentifier {
                name: name.internal.clone(),
                reason: error.reason().to_string(),
                source_location: source_location.cloned(),
            }
        })
    }

    fn declare_container(
        &self,
        name: &Name,
        stereotypes: &[String],
        scope: &DeclarationScope,
        source_location: &SourceLocation,
    ) -> Result<DeclarationScope, ClassPumlResolverError> {
        let (mut declared, _) =
            self.declare(name, IdentityKind::Other, scope, Some(source_location))?;
        if implicit_parents::is_grouping_container(stereotypes) {
            declared.id = scope.id.clone();
        }
        Ok(declared)
    }

    fn enclosing_namespace_id(&self, declared: &DeclarationScope) -> Option<String> {
        let parent = declared.id.parent();
        (!parent.is_empty()).then(|| parent.id())
    }

    fn declared_before(&self, reference_path: &str, reference_line: u32) -> bool {
        self.declared
            .get(reference_path)
            .is_some_and(|declared| declared.line < reference_line)
    }

    fn leaf_candidates(&self, leaf: &str, reference_line: u32) -> Vec<String> {
        self.name_map
            .get(leaf)
            .into_iter()
            .flatten()
            .filter(|path| self.declared_before(path, reference_line))
            .cloned()
            .collect()
    }

    fn push_entity(
        &mut self,
        entity: SimpleEntity,
        declared: &DeclarationScope,
        alias: Option<&str>,
    ) -> Result<(), ClassPumlResolverError> {
        let reference_path = declared.reference.id();

        if self.identity_scopes.contains_key(&entity.id) {
            return Err(ClassPumlResolverError::DuplicateEntity {
                entity_id: entity.id,
                source_location: entity.source_location,
            });
        }

        if self.declared.contains_key(&reference_path) {
            return Err(ClassPumlResolverError::DuplicateAlias {
                alias: leaf_key(&reference_path),
                source_location: entity.source_location,
            });
        }

        self.identity_scopes
            .insert(entity.id.clone(), declared.clone());
        self.declared.insert(
            reference_path.clone(),
            Declared {
                id: entity.id.clone(),
                line: entity.source_location.line,
            },
        );
        self.name_map
            .entry(declared.reference.leaf().to_string())
            .or_default()
            .push(reference_path);
        if let Some(alias) = alias {
            self.aliased.insert(entity.id.clone(), alias.to_string());
        }
        self.logic.entities.push(entity);
        Ok(())
    }

    /// Rule C lookup over reference paths; sees entities declared earlier,
    /// plus the scope-local hit. Yields the entity id.
    fn resolve_reference(
        &self,
        raw: &str,
        scope: &DeclarationScope,
        at: &SourceLocation,
    ) -> Result<String, ClassPumlResolverError> {
        let resolution = uid_normalization::resolve_reference(
            &scope.reference,
            raw,
            |path| self.declared.contains_key(path),
            |path| self.declared_before(path, at.line),
            |leaf| self.leaf_candidates(leaf, at.line),
        );

        match resolution {
            Resolution::Resolved(path) => Ok(self.declared[&path].id.clone()),
            Resolution::Unresolved => Err(self.unresolved(raw, scope, at)),
            Resolution::Ambiguous(paths) => {
                let mut candidates: Vec<String> = paths
                    .iter()
                    .map(|path| self.declared[path].id.clone())
                    .collect();
                candidates.sort();
                Err(ClassPumlResolverError::AmbiguousReference {
                    reference: raw.to_string(),
                    candidates,
                    source_location: at.clone(),
                })
            }
        }
    }

    /// Resolves `raw` in this file, then in the other files of the group if
    /// this file does not know it.
    fn resolve_endpoint(
        &self,
        raw: &str,
        scope: &DeclarationScope,
        at: &SourceLocation,
    ) -> Result<Endpoint, ClassPumlResolverError> {
        let error = match self.resolve_reference(raw, scope, at) {
            Ok(id) => return Ok(Endpoint { id, local: true }),
            Err(error @ ClassPumlResolverError::UnresolvedReference { .. }) => error,
            Err(error) => return Err(error),
        };

        let matches = self
            .peers
            .iter()
            .filter_map(|peer| Some((peer.resolve(raw)?, ())));
        match unique_peer_match(matches) {
            Ok(Some((id, ()))) => Ok(Endpoint { id, local: false }),
            Ok(None) => Err(error),
            Err(candidates) => Err(ClassPumlResolverError::AmbiguousReference {
                reference: raw.to_string(),
                candidates,
                source_location: at.clone(),
            }),
        }
    }

    /// `raw` names an aliased element by its name instead of its alias, or
    /// nothing at all. A path also hides its name behind an aliased package
    /// or namespace.
    fn unresolved(
        &self,
        raw: &str,
        scope: &DeclarationScope,
        at: &SourceLocation,
    ) -> ClassPumlResolverError {
        let through_scopes = is_identifier_path(raw);
        let hidden = |id: &str| {
            self.identity_scopes.contains_key(id)
                && if through_scopes {
                    self.alias_on_path(id).is_some()
                } else {
                    self.aliased.contains_key(id)
                }
        };
        let leaves = |leaf: &str| {
            self.identity_scopes
                .iter()
                .filter(|(id, identity)| {
                    identity.id.leaf() == leaf && self.aliased.contains_key(*id)
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        let by_name = uid_normalization::resolve_reference(&scope.id, raw, hidden, hidden, leaves);

        match by_name {
            Resolution::Resolved(id) => ClassPumlResolverError::NameOfAliasedElement {
                reference: raw.to_string(),
                alias: self.alias_on_path(&id).cloned().unwrap_or_default(),
                source_location: at.clone(),
            },
            _ => ClassPumlResolverError::UnresolvedReference {
                reference: raw.to_string(),
                source_location: at.clone(),
            },
        }
    }

    /// Alias of the entity or its nearest aliased container on its declared reference path.
    fn alias_on_path(&self, id: &str) -> Option<&String> {
        if let Some(alias) = self.aliased.get(id) {
            return Some(alias);
        }
        let mut scope = self.identity_scopes.get(id)?.reference.parent();
        loop {
            if let Some(alias) = self
                .scopes
                .get(&scope.id())
                .and_then(|container_id| self.aliased.get(container_id))
            {
                return Some(alias);
            }
            if scope.is_empty() {
                return None;
            }
            scope = scope.parent();
        }
    }

    /// Records a package or namespace; two with the same reference path but
    /// different ids share an alias.
    fn register_scope(
        &mut self,
        declared: &DeclarationScope,
        name: &Name,
        stereotypes: &[String],
        source_location: &SourceLocation,
    ) -> Result<(), ClassPumlResolverError> {
        let reference_path = declared.reference.id();
        let id = declared.id.id();

        match self.scopes.get(&reference_path) {
            Some(existing) if *existing != id => {
                return Err(ClassPumlResolverError::DuplicateAlias {
                    alias: leaf_key(&reference_path),
                    source_location: source_location.clone(),
                });
            }
            Some(_) => {}
            None => {
                self.scopes.insert(reference_path, id.clone());
            }
        }

        if !implicit_parents::is_grouping_container(stereotypes) {
            if let Some(alias) = &name.alias {
                self.aliased.insert(id, alias.clone());
            }
        }
        Ok(())
    }

    fn process_top_level(
        &mut self,
        elem: &ClassUmlTopLevel,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        match elem {
            ClassUmlTopLevel::TypeAlias(alias) => {
                self.push_namespace_type_alias(alias, scope);
            }
            ClassUmlTopLevel::Type(element) => {
                self.process_element(element, scope)?;
            }
            ClassUmlTopLevel::Namespace(ns) => {
                self.process_namespace(ns, scope)?;
            }
            ClassUmlTopLevel::Package(pkg) => {
                self.process_package(pkg, scope)?;
            }
        }
        Ok(())
    }

    fn process_declared_relations_top_level(
        &mut self,
        elem: &ClassUmlTopLevel,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        match elem {
            ClassUmlTopLevel::TypeAlias(_) => {}
            ClassUmlTopLevel::Type(element) => {
                self.process_declared_relations_element(element, scope)?;
            }
            ClassUmlTopLevel::Namespace(ns) => {
                self.process_namespace_declared_relations(ns, scope)?;
            }
            ClassUmlTopLevel::Package(pkg) => {
                self.process_package_declared_relations(pkg, scope)?;
            }
        }

        Ok(())
    }

    fn process_package(
        &mut self,
        pkg: &Package,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let nested =
            self.declare_container(&pkg.name, &pkg.stereotypes, scope, &pkg.source_location)?;
        self.register_scope(&nested, &pkg.name, &pkg.stereotypes, &pkg.source_location)?;

        for alias in &pkg.type_aliases {
            self.push_namespace_type_alias(alias, &nested);
        }

        for t in &pkg.types {
            self.process_element(t, &nested)?;
        }

        for sub in &pkg.packages {
            self.process_package(sub, &nested)?;
        }

        Ok(())
    }

    fn process_namespace(
        &mut self,
        ns: &Namespace,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let nested =
            self.declare_container(&ns.name, &ns.stereotypes, scope, &ns.source_location)?;
        self.register_scope(&nested, &ns.name, &ns.stereotypes, &ns.source_location)?;

        for alias in &ns.type_aliases {
            self.push_namespace_type_alias(alias, &nested);
        }

        for t in &ns.types {
            self.process_element(t, &nested)?;
        }

        for sub in &ns.namespaces {
            self.process_namespace(sub, &nested)?;
        }

        Ok(())
    }

    /// Resolves nested relationships once all entities are registered.
    fn process_package_declared_relations(
        &mut self,
        pkg: &Package,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let nested =
            self.declare_container(&pkg.name, &pkg.stereotypes, scope, &pkg.source_location)?;

        for t in &pkg.types {
            self.process_declared_relations_element(t, &nested)?;
        }

        for rel in &pkg.relationships {
            self.process_relationship(rel, &nested)?;
        }

        for sub in &pkg.packages {
            self.process_package_declared_relations(sub, &nested)?;
        }

        Ok(())
    }

    fn process_namespace_declared_relations(
        &mut self,
        ns: &Namespace,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let nested =
            self.declare_container(&ns.name, &ns.stereotypes, scope, &ns.source_location)?;

        for t in &ns.types {
            self.process_declared_relations_element(t, &nested)?;
        }

        for rel in &ns.relationships {
            self.process_relationship(rel, &nested)?;
        }

        for sub in &ns.namespaces {
            self.process_namespace_declared_relations(sub, &nested)?;
        }

        Ok(())
    }

    fn process_declared_relations_element(
        &mut self,
        element: &TypeDefinition,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        if let TypeDefinition::ClassLikeDef(def) = element {
            match &def.kind {
                ClassLikeKind::Class {
                    extends,
                    implements,
                    ..
                } => {
                    self.process_declared_relationships(
                        &def.declaration.name,
                        extends,
                        scope,
                        RelationType::Inheritance,
                        &def.declaration.source_location,
                    )?;
                    self.process_declared_relationships(
                        &def.declaration.name,
                        implements,
                        scope,
                        RelationType::Implementation,
                        &def.declaration.source_location,
                    )?;
                }
                ClassLikeKind::Interface { extends } => {
                    self.process_declared_relationships(
                        &def.declaration.name,
                        extends,
                        scope,
                        RelationType::Inheritance,
                        &def.declaration.source_location,
                    )?;
                }
                ClassLikeKind::Struct => {}
            }
        }

        Ok(())
    }

    fn process_declared_relationships(
        &mut self,
        source_name: &Name,
        targets: &[String],
        scope: &DeclarationScope,
        relation_type: RelationType,
        source_location: &SourceLocation,
    ) -> Result<(), ClassPumlResolverError> {
        if targets.is_empty() {
            return Ok(());
        }

        let (declared, _) = self.declare(
            source_name,
            IdentityKind::ClassLike,
            scope,
            Some(source_location),
        )?;
        let source = declared.id.id();

        for declared_target in targets {
            let target = self
                .resolve_endpoint(declared_target, scope, source_location)?
                .id;

            self.add_relationship(Relationship {
                source: source.clone(),
                target,
                relation_type,
                source_multiplicity: None,
                target_multiplicity: None,
                source_location: source_location.clone(),
            })?;
        }

        Ok(())
    }

    fn process_element(
        &mut self,
        element: &TypeDefinition,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        match element {
            TypeDefinition::EnumDef(def) => self.process_enum(def, scope),
            TypeDefinition::EntityDef(def) if self.is_function_entity(def) => {
                self.process_free_function_entity(def, scope)
            }
            TypeDefinition::EntityDef(_) => Ok(()),
            TypeDefinition::ClassLikeDef(def) => self.process_class(def, scope),
        }
    }

    fn is_function_entity(&self, def: &class_parser::EntityDef) -> bool {
        def.declaration
            .stereotypes
            .iter()
            .any(|stereotype| stereotype.eq_ignore_ascii_case("function"))
    }

    fn process_free_function_entity(
        &mut self,
        def: &class_parser::EntityDef,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let (declared, _) = self.declare(
            &def.declaration.name,
            IdentityKind::ClassLike,
            scope,
            Some(&def.declaration.source_location),
        )?;
        let enclosing_namespace_id = self.enclosing_namespace_id(&declared);

        self.logic
            .free_functions
            .extend(def.methods.iter().map(|method| FreeFunctionDecl {
                name: method.name.clone(),
                enclosing_namespace_id: enclosing_namespace_id.clone(),
                return_type: method.r#type.clone(),
                return_multiplicity: method.return_multiplicity.clone(),
                parameters: method.params.iter().map(Self::convert_param).collect(),
                template_parameters: Self::convert_template_parameters_with_pack_expansions(
                    &method.template_parameters,
                    &method.params,
                ),
                source_location: method.source_location.clone(),
            }));

        Ok(())
    }

    fn process_class(
        &mut self,
        def: &ClassLikeDef,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let entity_type = match &def.kind {
            ClassLikeKind::Class {
                is_abstract: true, ..
            } => EntityType::AbstractClass,
            ClassLikeKind::Class { .. } => EntityType::Class,
            ClassLikeKind::Struct => EntityType::Struct,
            ClassLikeKind::Interface { .. } => EntityType::Interface,
        };

        let name = &def.declaration.name;
        let stereotypes = &def.declaration.stereotypes;
        let attributes = &def.members.attributes;
        let type_aliases = &def.members.type_aliases;
        let methods = &def.members.methods;
        let template_parameters = &def.template_parameters;
        let source_location = &def.declaration.source_location;

        let (declared, _) =
            self.declare(name, IdentityKind::ClassLike, scope, Some(source_location))?;
        let id = declared.id.id();
        let owner_name = declared.id.leaf().to_string();

        let template_parameters =
            Self::convert_class_template_parameters(template_parameters, methods);

        let entity = SimpleEntity {
            id: id.clone(),
            name: strip_root_marker(name.alias.as_deref().unwrap_or(&name.internal)).to_string(),
            enclosing_namespace_id: self.enclosing_namespace_id(&declared),
            stereotypes: stereotypes.clone(),
            entity_type,
            template_kind: Default::default(),
            type_aliases: type_aliases.iter().map(Self::convert_type_alias).collect(),
            variables: attributes.iter().map(Self::convert_variable).collect(),
            methods: methods
                .iter()
                .map(|method| Self::convert_method(method, &owner_name))
                .collect(),
            template_parameters,
            enum_literals: vec![],
            relationships: vec![],
            source_location: source_location.clone(),
        };

        self.push_entity(entity, &declared, name.alias.as_deref())
    }

    fn convert_type_alias(type_alias: &ParserTypeAlias) -> TypeAlias {
        TypeAlias {
            alias: type_alias.alias.clone(),
            original_type: type_alias.original_type.clone(),
            source_location: type_alias.source_location.clone(),
            template_parameters: type_alias.template_parameters.clone(),
        }
    }

    fn push_namespace_type_alias(&mut self, alias: &ParserTypeAlias, scope: &DeclarationScope) {
        self.logic.namespace_type_aliases.push(NamespaceTypeAlias {
            type_alias: Self::convert_type_alias(alias),
            enclosing_namespace_id: (!scope.id.is_empty()).then(|| scope.id.id()),
        });
    }

    fn convert_variable(attr: &Attribute) -> MemberVariable {
        fn has_modifier(modifiers: &[String], expected: &str) -> bool {
            modifiers
                .iter()
                .any(|modifier| ClassResolver::normalize_modifier(modifier) == expected)
        }

        MemberVariable {
            name: attr.name.clone(),
            data_type: attr.r#type.clone(),
            visibility: Self::map_visibility(attr.visibility.clone()),
            is_static: has_modifier(&attr.modifiers, "static"),
            source_location: attr.source_location.clone(),
        }
    }

    fn convert_method(m: &ParserMethod, owner_name: &str) -> Method {
        fn has_modifier(modifiers: &[String], expected: &str) -> bool {
            modifiers
                .iter()
                .any(|modifier| ClassResolver::normalize_modifier(modifier) == expected)
        }

        let is_constructor = m.name == owner_name;
        let is_destructor = m.name == format!("~{}", owner_name);

        let is_abstract = has_modifier(&m.modifiers, "abstract");
        let is_override = has_modifier(&m.modifiers, "override");
        let is_final = has_modifier(&m.modifiers, "final");
        let is_const = has_modifier(&m.modifiers, "const");
        // A method that is abstract or overriding a base method is implicitly virtual in C++.
        let is_virtual = has_modifier(&m.modifiers, "virtual") || is_abstract || is_override;

        Method {
            name: m.name.clone(),
            is_conversion: m.is_conversion,
            return_type: m.r#type.clone(),
            return_multiplicity: m.return_multiplicity.clone(),
            visibility: Self::map_visibility(m.visibility.clone()),
            parameters: m.params.iter().map(Self::convert_param).collect(),
            template_parameters: Self::convert_template_parameters_with_pack_expansions(
                &m.template_parameters,
                &m.params,
            ),
            modifiers: MethodModifier::from_conditions([
                (has_modifier(&m.modifiers, "static"), MethodModifier::Static),
                (is_virtual, MethodModifier::Virtual),
                (is_abstract, MethodModifier::Abstract),
                (is_override, MethodModifier::Override),
                (
                    has_modifier(&m.modifiers, "noexcept"),
                    MethodModifier::Noexcept,
                ),
                (is_constructor, MethodModifier::Constructor),
                (is_destructor, MethodModifier::Destructor),
                (is_final, MethodModifier::Final),
                (is_const, MethodModifier::Const),
            ]),
            source_location: m.source_location.clone(),
        }
    }

    fn normalize_modifier(raw: &str) -> &str {
        raw.trim()
            .trim_start_matches("<<")
            .trim_end_matches(">>")
            .trim_start_matches('{')
            .trim_end_matches('}')
            .trim()
    }

    fn convert_class_template_parameters(
        parameters: &Option<Vec<TemplateParameter>>,
        methods: &[ParserMethod],
    ) -> Option<Vec<TemplateParameter>> {
        let mut converted = parameters.as_ref()?.clone();

        for method in methods {
            Self::append_pack_expansion_parameters(&mut converted, &method.params);
        }

        (!converted.is_empty()).then_some(converted)
    }

    fn convert_template_parameters_with_pack_expansions(
        parameters: &Option<Vec<TemplateParameter>>,
        params: &[ParserParam],
    ) -> Option<Vec<TemplateParameter>> {
        let mut converted = parameters.as_ref()?.clone();
        Self::append_pack_expansion_parameters(&mut converted, params);

        (!converted.is_empty()).then_some(converted)
    }

    fn append_pack_expansion_parameters(
        template_parameters: &mut Vec<TemplateParameter>,
        params: &[ParserParam],
    ) {
        for param in params.iter().filter(|param| param.is_pack_expansion) {
            let Some(pack_name) = param
                .param_type
                .as_ref()
                .map(|ty| ty.raw_text.as_str())
                .and_then(Self::infer_pack_name_from_param_type)
            else {
                continue;
            };

            if !template_parameters
                .iter()
                .any(|parameter| parameter.name() == pack_name)
            {
                template_parameters.push(TemplateParameter::Type {
                    name: pack_name.to_string(),
                    is_pack: true,
                    default_type: None,
                });
            }
        }
    }

    fn infer_pack_name_from_param_type(param_type: &str) -> Option<&str> {
        let trimmed = param_type.trim();
        let candidate = trimmed.strip_suffix("&&").unwrap_or(trimmed).trim();

        (!candidate.is_empty()).then_some(candidate)
    }

    fn convert_param(param: &ParserParam) -> FunctionArgument {
        FunctionArgument {
            name: param.name.clone().unwrap_or_default(),
            param_type: param.param_type.clone(),
            direction: param.direction,
            multiplicity: param.multiplicity.clone(),
            is_variadic: param.is_c_variadic,
            is_pack_expansion: param.is_pack_expansion,
        }
    }

    fn process_enum(
        &mut self,
        def: &EnumDef,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let (declared, _) = self.declare(
            &def.declaration.name,
            IdentityKind::ClassLike,
            scope,
            Some(&def.declaration.source_location),
        )?;
        let id = declared.id.id();

        let mut last_value: Option<i128> = None;
        let literals = def
            .items
            .iter()
            .map(|item| {
                let value = match &item.value {
                    Some(EnumValue::Literal(v)) => v
                        .parse::<i128>()
                        .ok()
                        .or_else(|| last_value.map(|lv| lv + 1))
                        .or(Some(0)),
                    Some(EnumValue::Description(_)) | None => {
                        last_value.map(|lv| lv + 1).or(Some(0))
                    }
                };

                last_value = value;

                EnumLiteral {
                    name: item.name.clone(),
                    value,
                    source_location: item.source_location.clone(),
                }
            })
            .collect();

        let entity = SimpleEntity {
            id: id.clone(),
            name: strip_root_marker(
                def.declaration
                    .name
                    .alias
                    .as_deref()
                    .unwrap_or(&def.declaration.name.internal),
            )
            .to_string(),
            enclosing_namespace_id: self.enclosing_namespace_id(&declared),
            stereotypes: def.declaration.stereotypes.clone(),
            entity_type: EntityType::Enum,
            template_kind: Default::default(),
            type_aliases: vec![],
            variables: vec![],
            methods: vec![],
            template_parameters: None,
            enum_literals: literals,
            relationships: vec![],
            source_location: def.declaration.source_location.clone(),
        };

        self.push_entity(entity, &declared, def.declaration.name.alias.as_deref())
    }

    fn convert_arrow(
        &self,
        arrow: &Arrow,
        at: &SourceLocation,
    ) -> Result<(RelationType, bool), ClassPumlResolverError> {
        let left = arrow.left.as_ref().map(|d| d.raw.as_str()).unwrap_or("");
        let line = arrow.line.raw.as_str();
        let right = arrow.right.as_ref().map(|d| d.raw.as_str()).unwrap_or("");

        // ---------------- Inheritance ----------------
        // A <|-- B   => B extends A  (reversed)
        if left == "<|" && line == "--" {
            return Ok((RelationType::Inheritance, true));
        }
        // A --|> B   => A extends B  (normal)
        if line == "--" && right == "|>" {
            return Ok((RelationType::Inheritance, false));
        }

        // ---------------- Implementation ----------------
        // A <|.. B   => B implements A (reversed)
        if left == "<|" && line == ".." {
            return Ok((RelationType::Implementation, true));
        }
        // A ..|> B   => A implements B (normal)
        if line == ".." && right == "|>" {
            return Ok((RelationType::Implementation, false));
        }

        // ---------------- Composition ----------------
        // The diamond marks the owner: normalize owner -> part.
        if left == "*" {
            return Ok((RelationType::Composition, false));
        }
        if right == "*" {
            return Ok((RelationType::Composition, true));
        }

        // ---------------- Aggregation ----------------
        // The diamond marks the owner: normalize owner -> part.
        if left == "o" {
            return Ok((RelationType::Aggregation, false));
        }
        if right == "o" {
            return Ok((RelationType::Aggregation, true));
        }

        // ---------------- Association ----------------
        if line == "-" && right == ">" {
            return Ok((RelationType::Association, false));
        }
        if left == "<" && line == "-" {
            return Ok((RelationType::Association, true));
        }
        if line == "--" && right == ">" {
            return Ok((RelationType::Association, false));
        }
        if left == "<" && line == "--" {
            return Ok((RelationType::Association, true));
        }

        // ---------------- Dependency ----------------
        if line == ".." && right == ">" {
            return Ok((RelationType::Dependency, false));
        }
        if left == "<" && line == ".." {
            return Ok((RelationType::Dependency, true));
        }

        Err(ClassPumlResolverError::InvalidRelationship {
            from: left.to_string(),
            to: right.to_string(),
            reason: format!("Unsupported arrow pattern: {}{}{}", left, line, right),
            source_location: at.clone(),
        })
    }

    fn process_relationship(
        &mut self,
        rel: &ParserRelationship,
        scope: &DeclarationScope,
    ) -> Result<(), ClassPumlResolverError> {
        let left = self.resolve_endpoint(&rel.left, scope, &rel.source_location)?;
        let right = self.resolve_endpoint(&rel.right, scope, &rel.source_location)?;

        let (relation_type, reversed) = self.convert_arrow(&rel.arrow, &rel.source_location)?;

        let (source, target) = if reversed {
            (right, left)
        } else {
            (left, right)
        };
        if !source.local {
            return Err(ClassPumlResolverError::CrossFileRelationSource {
                reference: source.id,
                source_location: rel.source_location.clone(),
            });
        }
        let (source_id, target_id) = (source.id, target.id);

        let (source_multiplicity, target_multiplicity) = if reversed {
            (
                rel.right_multiplicity.clone(),
                rel.left_multiplicity.clone(),
            )
        } else {
            (
                rel.left_multiplicity.clone(),
                rel.right_multiplicity.clone(),
            )
        };

        self.add_relationship(Relationship {
            source: source_id,
            target: target_id,
            relation_type,
            source_multiplicity,
            target_multiplicity,
            source_location: rel.source_location.clone(),
        })?;

        Ok(())
    }

    fn add_relationship(
        &mut self,
        relationship: Relationship,
    ) -> Result<(), ClassPumlResolverError> {
        let source_id = &relationship.source;
        let source_entity = self
            .logic
            .entities
            .iter_mut()
            .find(|entity| entity.id == *source_id)
            .ok_or_else(|| {
                ClassPumlResolverError::Internal(format!(
                    "resolved source {source_id} is not an entity"
                ))
            })?;

        source_entity.relationships.push(relationship);
        Ok(())
    }
}

impl DiagramResolver for ClassResolver {
    type Document = ClassUmlFile;
    type Output = ClassDiagram;
    type Error = ClassPumlResolverError;

    fn resolve(&mut self, document: &Self::Document) -> Result<Self::Output, Self::Error> {
        self.name_map.clear();
        self.declared.clear();
        self.identity_scopes.clear();
        self.aliased.clear();
        self.implicit_parents.clear();
        self.peers.clear();

        self.logic.name = document.name.clone();

        self.analyze(document)?;

        let logic_class = std::mem::replace(
            &mut self.logic,
            ClassDiagram {
                source: None,
                name: String::new(),
                entities: Vec::new(),
                free_functions: Vec::new(),
                namespace_type_aliases: Vec::new(),
            },
        );

        Ok(logic_class)
    }

    /// Resolves the files of one view together: see [`group_resolution`] for
    /// reparenting; a relationship endpoint unknown to its own file resolves in
    /// the other files, but a relationship source must be local.
    ///
    /// Returns one diagram per document, holding only what it declares.
    fn resolve_group(
        documents: &[DiagramSource<'_, ClassUmlFile>],
    ) -> Result<Vec<Self::Output>, GroupResolveError<Self::Error>> {
        let mut resolvers: Vec<ClassResolver> = implicit_parents::discover(documents)?
            .into_iter()
            .zip(documents)
            .map(|(implicit_parents, document)| {
                let mut resolver = ClassResolver::new();
                resolver.implicit_parents = implicit_parents;
                resolver.logic.name = document.document.name.clone();
                resolver
            })
            .collect();

        for (resolver, document) in resolvers.iter_mut().zip(documents) {
            resolver
                .declare_entities(document.document)
                .map_err(|source| GroupResolveError::in_file(document.name, source))?;
        }

        let tables: Vec<Rc<ReferenceTable>> = resolvers
            .iter()
            .map(|resolver| Rc::new(resolver.reference_table()))
            .collect();
        for (index, (resolver, document)) in resolvers.iter_mut().zip(documents).enumerate() {
            resolver.peers = tables
                .iter()
                .enumerate()
                .filter(|(peer_index, _)| *peer_index != index)
                .map(|(_, table)| Rc::clone(table))
                .collect();
            resolver
                .resolve_relations(document.document)
                .map_err(|source| GroupResolveError::in_file(document.name, source))?;
        }

        Ok(resolvers
            .into_iter()
            .map(|resolver| resolver.logic)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use class_parser::{ClassLikeDef, ClassLikeKind, EnumItem, Name};
    use parser_core::common_ast::{ArrowDecor, ArrowLine};

    fn at(line: u32) -> SourceLocation {
        SourceLocation::new("test.puml", line)
    }

    // ----------------------------
    // whl Name / Class / Arrow
    // ----------------------------
    fn make_name(name: &str) -> Name {
        Name {
            internal: name.to_string(),
            alias: None,
        }
    }

    fn make_class_at(name: &str, line: u32) -> TypeDefinition {
        TypeDefinition::ClassLikeDef(ClassLikeDef {
            declaration: class_parser::DeclarationCommon {
                name: make_name(name),
                namespace: "".to_string(),
                package: "".to_string(),
                stereotypes: Vec::new(),
                source_location: SourceLocation::new("test.puml", line),
            },
            template_parameters: None,
            members: class_parser::ClassLikeMembers::default(),
            kind: ClassLikeKind::Class {
                is_abstract: false,
                extends: vec![],
                implements: vec![],
            },
        })
    }

    fn make_class(name: &str) -> TypeDefinition {
        make_class_at(name, 1)
    }

    fn make_aliased_class(internal: &str, alias: &str) -> TypeDefinition {
        let mut element = make_class(internal);
        if let TypeDefinition::ClassLikeDef(def) = &mut element {
            def.declaration.name.alias = Some(alias.to_string());
        }
        element
    }

    fn make_enum(name: &str, items: Vec<&str>) -> TypeDefinition {
        TypeDefinition::EnumDef(EnumDef {
            declaration: class_parser::DeclarationCommon {
                name: make_name(name),
                namespace: "".to_string(),
                package: "".to_string(),
                source_location: SourceLocation::new("test.puml", 1),
                stereotypes: Vec::new(),
            },
            items: items
                .into_iter()
                .map(|n| EnumItem {
                    name: n.to_string(),
                    value: None,
                    source_location: SourceLocation::new("test.puml", 0),
                })
                .collect(),
        })
    }

    fn make_arrow(left: Option<&str>, line: &str, right: Option<&str>) -> Arrow {
        Arrow {
            left: left.map(|v| ArrowDecor { raw: v.to_string() }),
            line: ArrowLine {
                raw: line.to_string(),
            },
            middle: None,
            right: right.map(|v| ArrowDecor { raw: v.to_string() }),
        }
    }

    // ----------------------------
    // process_class
    // ----------------------------
    #[test]
    fn test_convert_param_preserves_explicit_direction() {
        use class_diagram::ParameterDirection::{In, InOut, Out};
        for direction in [Some(In), Some(Out), Some(InOut), None] {
            let parameter = ParserParam {
                name: Some("value".to_string()),
                param_type: Some("T".into()),
                direction,
                multiplicity: None,
                is_c_variadic: false,
                is_pack_expansion: false,
            };
            let converted = ClassResolver::convert_param(&parameter);
            assert_eq!(converted.direction, direction);
            assert_eq!(converted.multiplicity, None);
            assert_eq!(converted.name, "value");
            assert_eq!(
                converted.param_type.as_ref().map(|ty| ty.raw_text.as_str()),
                Some("T"),
            );
        }
    }

    #[test]
    fn test_qualified_names_resolve_by_path_and_leaf() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        resolver.process_element(&make_class("A.B"), &root).unwrap();
        resolver
            .process_element(&make_class("D::E"), &root)
            .unwrap();

        assert_eq!(resolver.logic.entities[0].id, "A.B");
        assert_eq!(
            resolver.logic.entities[0].enclosing_namespace_id.as_deref(),
            Some("A")
        );
        assert_eq!(resolver.logic.entities[1].id, "D.E");
        assert_eq!(
            resolver.logic.entities[1].enclosing_namespace_id.as_deref(),
            Some("D")
        );
        assert_eq!(
            resolver.resolve_reference("A.B", &root, &at(10)).unwrap(),
            "A.B"
        );
        assert_eq!(
            resolver.resolve_reference("D::E", &root, &at(10)).unwrap(),
            "D.E"
        );
        assert_eq!(
            resolver.resolve_reference("B", &root, &at(10)).unwrap(),
            "A.B"
        );
        assert_eq!(
            resolver.resolve_reference("E", &root, &at(10)).unwrap(),
            "D.E"
        );
    }

    #[test]
    fn test_rooted_declaration_ignores_same_id_implicit_parent() {
        for name in ["::A", ".A"] {
            let mut resolver = ClassResolver::new();
            resolver
                .implicit_parents
                .insert("A".to_string(), InternalScope::from_path("P"));
            let root = DeclarationScope::default();
            resolver
                .process_element(&make_class_at(name, 1), &root)
                .unwrap();

            assert_eq!(resolver.logic.entities[0].id, "A");
            assert_eq!(resolver.logic.entities[0].enclosing_namespace_id, None);
            assert!(matches!(
                resolver.process_element(&make_class_at("A", 2), &root),
                Err(ClassPumlResolverError::DuplicateAlias { alias, .. }) if alias == "A"
            ));
        }
    }

    #[test]
    fn test_root_markers_preserve_absolute_scope() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        resolver
            .process_element(&make_class_at("A", 0), &root)
            .unwrap();

        for name in ["::A", ".A"] {
            let endpoint = resolver.resolve_endpoint(name, &root, &at(3)).unwrap();
            assert_eq!(endpoint.id, "A");
            assert!(endpoint.local);
            let (declared, _) = resolver
                .declare(
                    &make_name(name),
                    IdentityKind::ClassLike,
                    &DeclarationScope::from_path("P"),
                    Some(&SourceLocation::new("test.puml", 3)),
                )
                .unwrap();
            assert_eq!(declared.id.id(), "A");
        }
    }

    #[test]
    fn test_qualified_names_nest_under_explicit_namespace() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        let (namespace, _) = resolver
            .declare(
                &make_name("A.B"),
                IdentityKind::Other,
                &root,
                Some(&SourceLocation::new("test.puml", 1)),
            )
            .unwrap();
        resolver
            .process_element(&make_class("C.D"), &namespace)
            .unwrap();

        assert_eq!(namespace.id.parent(), InternalScope::from_path("A"));
        assert_eq!(resolver.logic.entities[0].id, "A.B.C.D");
        assert_eq!(
            resolver.logic.entities[0].enclosing_namespace_id.as_deref(),
            Some("A.B.C")
        );
        assert_eq!(
            resolver
                .resolve_reference("A.B.C.D", &root, &at(10))
                .unwrap(),
            "A.B.C.D"
        );
        assert_eq!(
            resolver.resolve_reference("D", &root, &at(10)).unwrap(),
            "A.B.C.D"
        );
    }

    #[test]
    fn test_reparenting_preserves_namespace_segments() {
        let mut resolver = ClassResolver::new();
        resolver
            .implicit_parents
            .insert("A.B".to_string(), InternalScope::from_path("pkg"));
        resolver
            .process_element(&make_class("A.B"), &DeclarationScope::default())
            .unwrap();

        assert_eq!(resolver.logic.entities[0].id, "pkg.A.B");
        assert_eq!(
            resolver.logic.entities[0].enclosing_namespace_id.as_deref(),
            Some("pkg.A")
        );
    }

    #[test]
    fn test_qualified_and_nested_declarations_reject_duplicate_ids() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(&make_class("A.B"), &DeclarationScope::default())
            .unwrap();
        assert!(matches!(
            resolver.process_element(&make_class("B"), &DeclarationScope::from_path("A")),
            Err(ClassPumlResolverError::DuplicateEntity { entity_id, .. }) if entity_id == "A.B"
        ));
    }

    #[test]
    fn test_process_class() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(&make_class("User"), &DeclarationScope::default())
            .unwrap();
        assert_eq!(resolver.logic.entities.len(), 1);

        let entity = &resolver.logic.entities[0];
        assert_eq!(entity.id, "User");
        assert_eq!(entity.name, "User");
        assert_eq!(entity.entity_type, EntityType::Class);
    }

    #[test]
    fn test_process_class_uses_name_for_id_leaf() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(
                &make_aliased_class("Foo", "F"),
                &DeclarationScope::from_path("pkg"),
            )
            .unwrap();

        let entity = &resolver.logic.entities[0];
        assert_eq!(entity.id, "pkg.Foo");
        assert_eq!(entity.name, "F");
        assert_eq!(entity.enclosing_namespace_id.as_deref(), Some("pkg"));
    }

    #[test]
    fn test_process_class_qualified_name_with_alias() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(
                &make_aliased_class("score::x::Y", "Y"),
                &DeclarationScope::from_path("p"),
            )
            .unwrap();

        let entity = &resolver.logic.entities[0];
        assert_eq!(entity.id, "p.score.x.Y");
        assert_eq!(entity.name, "Y");
        assert_eq!(entity.enclosing_namespace_id.as_deref(), Some("p.score.x"));
    }

    #[test]
    fn test_process_class_template_arguments_are_not_part_of_the_name() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(
                &make_aliased_class("Proxy<Spec...>", "P"),
                &DeclarationScope::default(),
            )
            .unwrap();

        assert_eq!(resolver.logic.entities[0].id, "Proxy");
    }

    #[test]
    fn test_process_class_prose_name_is_invalid() {
        let mut resolver = ClassResolver::new();
        let result = resolver.process_element(
            &make_aliased_class("Some prose", "P"),
            &DeclarationScope::default(),
        );

        assert!(matches!(
            result,
            Err(ClassPumlResolverError::InvalidIdentifier { ref name, .. }) if name == "Some prose"
        ));
    }

    #[test]
    fn test_constructor_of_aliased_class_is_recognized() {
        let mut element = make_aliased_class("score::Foo", "F");
        if let TypeDefinition::ClassLikeDef(def) = &mut element {
            def.members.methods.push(ParserMethod {
                name: "Foo".to_string(),
                ..Default::default()
            });
        }

        let mut resolver = ClassResolver::new();
        resolver
            .process_element(&element, &DeclarationScope::default())
            .unwrap();

        assert!(resolver.logic.entities[0].methods[0]
            .modifiers
            .contains(&MethodModifier::Constructor));
    }

    #[test]
    fn test_duplicate_entity_ids_are_rejected() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(&make_class("User"), &DeclarationScope::default())
            .unwrap();

        let result = resolver.process_element(&make_class("User"), &DeclarationScope::default());

        assert!(matches!(
            result,
            Err(ClassPumlResolverError::DuplicateEntity { ref entity_id, .. }) if entity_id == "User"
        ));
    }

    #[test]
    fn test_duplicate_alias_is_rejected() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(
                &make_aliased_class("a::Foo", "F"),
                &DeclarationScope::default(),
            )
            .unwrap();

        let result = resolver.process_element(
            &make_aliased_class("b::Bar", "F"),
            &DeclarationScope::default(),
        );

        assert!(matches!(
            result,
            Err(ClassPumlResolverError::DuplicateAlias { ref alias, .. }) if alias == "F"
        ));
    }

    // ----------------------------
    // process_enum
    // ----------------------------
    #[test]
    fn test_process_enum() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(
                &make_enum("Color", vec!["Red", "Green", "Blue"]),
                &DeclarationScope::default(),
            )
            .unwrap();

        assert_eq!(resolver.logic.entities.len(), 1);

        let entity = &resolver.logic.entities[0];
        assert_eq!(entity.id, "Color");
        assert_eq!(entity.entity_type, EntityType::Enum);
        assert_eq!(entity.enum_literals.len(), 3);
    }

    // ----------------------------
    // resolve_reference (Rule C)
    // ----------------------------
    #[test]
    fn test_resolve_reference_direct_scope_hit() {
        let mut resolver = ClassResolver::new();
        let scope = DeclarationScope::from_path("core");
        resolver
            .process_element(&make_class("User"), &scope)
            .unwrap();

        let resolved = resolver
            .resolve_reference("User", &scope, &at(100))
            .unwrap();
        assert_eq!(resolved, "core.User");
    }

    #[test]
    fn test_resolve_reference_qualified_path_from_root() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(
                &make_class("User"),
                &DeclarationScope::from_path("core::geometry"),
            )
            .unwrap();

        let resolved = resolver
            .resolve_reference(
                "core::geometry::User",
                &DeclarationScope::default(),
                &at(100),
            )
            .unwrap();

        assert_eq!(resolved, "core.geometry.User");
    }

    #[test]
    fn test_resolve_reference_falls_back_to_unique_leaf() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(&make_class("User"), &DeclarationScope::from_path("core"))
            .unwrap();

        let resolved = resolver
            .resolve_reference("User", &DeclarationScope::from_path("other"), &at(100))
            .unwrap();

        assert_eq!(resolved, "core.User");
    }

    #[test]
    fn test_resolve_reference_several_leaves_is_ambiguous() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(&make_class("User"), &DeclarationScope::from_path("p"))
            .unwrap();
        resolver
            .process_element(&make_class("User"), &DeclarationScope::from_path("q"))
            .unwrap();

        let result = resolver.resolve_reference("User", &DeclarationScope::default(), &at(100));

        assert!(matches!(
            result,
            Err(ClassPumlResolverError::AmbiguousReference { ref candidates, .. })
                if candidates == &["p.User".to_string(), "q.User".to_string()]
        ));
    }

    #[test]
    fn test_resolve_reference_only_sees_elements_declared_before_it() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(
                &make_class_at("User", 10),
                &DeclarationScope::from_path("p"),
            )
            .unwrap();

        let too_early = resolver.resolve_reference("User", &DeclarationScope::default(), &at(5));
        assert!(matches!(
            too_early,
            Err(ClassPumlResolverError::UnresolvedReference { .. })
        ));

        let resolved = resolver
            .resolve_reference("User", &DeclarationScope::default(), &at(20))
            .unwrap();
        assert_eq!(resolved, "p.User");
    }

    #[test]
    fn test_resolve_reference_direct_scope_hit_ignores_declaration_order() {
        let mut resolver = ClassResolver::new();
        let scope = DeclarationScope::from_path("p");
        resolver
            .process_element(&make_class_at("User", 10), &scope)
            .unwrap();

        let resolved = resolver.resolve_reference("User", &scope, &at(1)).unwrap();
        assert_eq!(resolved, "p.User");
    }

    #[test]
    fn test_resolve_reference_root_marker_bypasses_scope() {
        let mut resolver = ClassResolver::new();
        resolver
            .process_element(&make_class("X"), &DeclarationScope::default())
            .unwrap();
        resolver
            .process_element(&make_class("X"), &DeclarationScope::from_path("a"))
            .unwrap();

        let resolved = resolver
            .resolve_reference(".X", &DeclarationScope::from_path("a"), &at(100))
            .unwrap();
        assert_eq!(resolved, "X");
    }

    #[test]
    fn test_resolve_reference_uses_the_alias_and_yields_the_id() {
        let mut resolver = ClassResolver::new();
        let scope = DeclarationScope::from_path("p");
        resolver
            .process_element(&make_aliased_class("score::x::Y", "Y"), &scope)
            .unwrap();

        assert_eq!(
            resolver.resolve_reference("Y", &scope, &at(100)).unwrap(),
            "p.score.x.Y"
        );
        assert_eq!(
            resolver
                .resolve_reference("p::Y", &DeclarationScope::default(), &at(100))
                .unwrap(),
            "p.score.x.Y"
        );
    }

    #[test]
    fn test_resolve_reference_by_name_of_aliased_element_is_reported() {
        let mut resolver = ClassResolver::new();
        let scope = DeclarationScope::from_path("p");
        resolver
            .process_element(&make_aliased_class("score::x::Y", "Z"), &scope)
            .unwrap();

        for raw in ["Y", "score::x::Y"] {
            let result = resolver.resolve_reference(raw, &scope, &at(100));
            assert!(
                matches!(
                    result,
                    Err(ClassPumlResolverError::NameOfAliasedElement { ref alias, .. }) if alias == "Z"
                ),
                "{raw}"
            );
        }
    }

    // ----------------------------
    // package alias
    // ----------------------------
    fn make_package(name: &str, alias: Option<&str>, types: Vec<TypeDefinition>) -> Package {
        let mut package_name = make_name(name);
        package_name.alias = alias.map(str::to_string);
        Package {
            name: package_name,
            stereotypes: Vec::new(),
            source_location: SourceLocation::new("test.puml", 3),
            types,
            type_aliases: vec![],
            relationships: vec![],
            packages: vec![],
        }
    }

    #[test]
    fn test_duplicate_package_alias_is_rejected() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        resolver
            .process_package(&make_package("a", Some("X"), vec![]), &root)
            .unwrap();

        let result = resolver.process_package(&make_package("b", Some("X"), vec![]), &root);

        assert!(matches!(
            result,
            Err(ClassPumlResolverError::DuplicateAlias { ref alias, ref source_location })
                if alias == "X" && source_location.line == 3
        ));
    }

    #[test]
    fn test_reopened_package_is_not_a_duplicate() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();

        resolver
            .process_package(&make_package("a", Some("X"), vec![]), &root)
            .unwrap();
        resolver
            .process_package(&make_package("a", Some("X"), vec![]), &root)
            .unwrap();
    }

    #[test]
    fn test_name_of_aliased_package_is_reported() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        let package = make_package("a::b", Some("B"), vec![make_class("C")]);
        resolver.process_package(&package, &root).unwrap();

        assert_eq!(
            resolver.resolve_reference("B::C", &root, &at(100)).unwrap(),
            "a.b.C"
        );
        assert!(matches!(
            resolver.resolve_reference("a::b::C", &root, &at(100)),
            Err(ClassPumlResolverError::NameOfAliasedElement { ref alias, .. }) if alias == "B"
        ));
    }

    #[test]
    fn test_forward_reference_into_an_aliased_package_is_unresolved() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        let package = make_package("a", Some("A"), vec![make_class_at("C", 10)]);
        resolver.process_package(&package, &root).unwrap();

        assert!(matches!(
            resolver.resolve_reference("C", &root, &at(5)),
            Err(ClassPumlResolverError::UnresolvedReference { .. })
        ));
    }

    #[test]
    fn test_alias_on_path_follows_declared_scopes() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        resolver
            .process_package(&make_package("a", Some("A"), vec![]), &root)
            .unwrap();
        resolver
            .process_package(&make_package("a.b", None, vec![make_class("C.D")]), &root)
            .unwrap();

        assert_eq!(resolver.alias_on_path("a.b.C.D"), None);

        resolver
            .process_package(
                &make_package("x.y", Some("XY"), vec![make_class("C.D")]),
                &root,
            )
            .unwrap();
        assert_eq!(
            resolver.alias_on_path("x.y.C.D").map(String::as_str),
            Some("XY")
        );
    }

    #[test]
    fn test_qualified_aliased_class_name_is_reported() {
        let mut resolver = ClassResolver::new();
        let root = DeclarationScope::default();
        let scope = DeclarationScope::from_path("pkg");
        resolver
            .process_element(&make_aliased_class("A::B", "AB"), &scope)
            .unwrap();

        for raw in ["pkg.A.B", "pkg::A::B", "B"] {
            assert!(
                matches!(
                    resolver.resolve_reference(raw, &root, &at(100)),
                    Err(ClassPumlResolverError::NameOfAliasedElement { alias, .. }) if alias == "AB"
                ),
                "{raw}"
            );
        }
        assert!(matches!(
            resolver.resolve_reference("A.B", &root, &at(100)),
            Err(ClassPumlResolverError::UnresolvedReference { .. })
        ));
    }

    // ----------------------------
    // convert_arrow
    // ----------------------------
    #[test]
    fn test_convert_arrow_cases() {
        let resolver = ClassResolver::new();

        struct Case {
            arrow: Arrow,
            expected_ty: RelationType,
            expected_reversed: bool,
        }

        let cases = vec![
            Case {
                arrow: make_arrow(Some("<|"), "--", None),
                expected_ty: RelationType::Inheritance,
                expected_reversed: true,
            },
            Case {
                arrow: make_arrow(None, "--", Some("|>")),
                expected_ty: RelationType::Inheritance,
                expected_reversed: false,
            },
            Case {
                arrow: make_arrow(None, "--", Some(">")),
                expected_ty: RelationType::Association,
                expected_reversed: false,
            },
            Case {
                arrow: make_arrow(None, "..", Some("|>")),
                expected_ty: RelationType::Implementation,
                expected_reversed: false,
            },
            Case {
                arrow: make_arrow(None, "--", Some("*")),
                expected_ty: RelationType::Composition,
                expected_reversed: true,
            },
            Case {
                arrow: make_arrow(None, "--", Some("o")),
                expected_ty: RelationType::Aggregation,
                expected_reversed: true,
            },
            Case {
                arrow: make_arrow(Some("<"), "--", None),
                expected_ty: RelationType::Association,
                expected_reversed: true,
            },
            Case {
                arrow: make_arrow(Some("<"), "..", None),
                expected_ty: RelationType::Dependency,
                expected_reversed: true,
            },
        ];

        for (i, case) in cases.into_iter().enumerate() {
            let (ty, reversed) = resolver.convert_arrow(&case.arrow, &at(1)).unwrap();

            assert_eq!(ty, case.expected_ty, "case {} failed: type mismatch", i);
            assert_eq!(
                reversed, case.expected_reversed,
                "case {} failed: reversed mismatch",
                i
            );
        }
    }

    #[test]
    fn test_convert_arrow_invalid() {
        let resolver = ClassResolver::new();

        let invalid_cases = vec![
            make_arrow(Some("?"), "~~", Some("?")),
            make_arrow(None, "--", None),
            make_arrow(None, "..", None),
            make_arrow(Some("+"), "-", None),
        ];

        for arrow in invalid_cases {
            let result = resolver.convert_arrow(&arrow, &at(1));
            assert!(matches!(
                result,
                Err(ClassPumlResolverError::InvalidRelationship { .. })
            ));
        }
    }

    // ----------------------------
    // relationship
    // ----------------------------
    #[test]
    fn test_process_relationship_inheritance() {
        let mut resolver = ClassResolver::new();

        resolver
            .process_element(&make_class("A"), &DeclarationScope::default())
            .unwrap();
        resolver
            .process_element(&make_class("B"), &DeclarationScope::default())
            .unwrap();

        let rel = ParserRelationship {
            left: "A".to_string(),
            right: "B".to_string(),
            arrow: make_arrow(Some("<|"), "--", None),
            left_multiplicity: None,
            right_multiplicity: None,
            label: Some("<<label>>".to_string()),
            source_location: SourceLocation::new("test.puml", 42),
        };

        resolver
            .process_relationship(&rel, &DeclarationScope::default())
            .unwrap();

        let source_entity = resolver
            .logic
            .entities
            .iter()
            .find(|entity| entity.id == "B")
            .expect("missing source entity");
        assert_eq!(source_entity.relationships.len(), 1);

        let r = &source_entity.relationships[0];
        assert_eq!(r.source, "B");
        assert_eq!(r.target, "A");
        assert_eq!(r.relation_type, RelationType::Inheritance);
        assert_eq!(r.source_location.line, 42);
    }

    #[test]
    fn test_process_relationship_unresolved_left() {
        let mut resolver = ClassResolver::new();

        let rel = ParserRelationship {
            left: "UnknownA".to_string(),
            right: "KnownB".to_string(),
            arrow: make_arrow(None, "--", Some(">")),
            left_multiplicity: None,
            right_multiplicity: None,
            label: None,
            source_location: SourceLocation::new("test.puml", 0),
        };

        let result = resolver.process_relationship(&rel, &DeclarationScope::default());

        assert!(matches!(
            result,
            Err(ClassPumlResolverError::UnresolvedReference { ref reference, .. }) if reference == "UnknownA"
        ));
    }

    // ----------------------------
    // namespace
    // ----------------------------
    #[test]
    fn test_process_namespace() {
        let mut resolver = ClassResolver::new();

        let ns = Namespace {
            name: make_name("core::geometry"),
            stereotypes: Vec::new(),
            source_location: SourceLocation::new("test.puml", 1),
            types: vec![make_class("User")],
            type_aliases: vec![],
            relationships: vec![],
            namespaces: vec![],
        };

        resolver
            .process_namespace(&ns, &DeclarationScope::default())
            .unwrap();

        assert_eq!(resolver.logic.entities.len(), 1);

        let entity = &resolver.logic.entities[0];
        assert_eq!(entity.id, "core.geometry.User");
    }

    // ----------------------------
    // resolve integration
    // ----------------------------
    #[test]
    fn test_visit_document_simple() {
        let mut resolver = ClassResolver::new();

        let file = ClassUmlFile {
            name: "test".to_string(),
            elements: vec![ClassUmlTopLevel::Type(make_class("User"))],
            relationships: vec![],
            ..Default::default()
        };

        let logic = resolver.resolve(&file).unwrap();
        assert_eq!(logic.name, "test");
        assert_eq!(logic.entities.len(), 1);
        assert_eq!(logic.entities[0].id, "User");
        assert!(logic.entities[0].relationships.is_empty());
        assert_eq!(logic.entities[0].source_location.file.as_ref(), "test.puml");
    }

    // ----------------------------
    // top_level
    // ----------------------------
    #[test]
    fn test_process_top_level_enum_and_namespace() {
        let cases = vec![
            ClassUmlTopLevel::Type(TypeDefinition::EnumDef(EnumDef {
                declaration: class_parser::DeclarationCommon {
                    name: make_name("MyEnum"),
                    namespace: "".to_string(),
                    package: "".to_string(),
                    source_location: SourceLocation::new("test.puml", 1),
                    stereotypes: Vec::new(),
                },
                items: vec![],
            })),
            ClassUmlTopLevel::Namespace(Namespace {
                name: make_name("ns"),
                stereotypes: Vec::new(),
                source_location: SourceLocation::new("test.puml", 1),
                types: vec![],
                type_aliases: vec![],
                relationships: vec![],
                namespaces: vec![],
            }),
        ];

        for case in cases {
            let mut resolver = ClassResolver::new();
            assert!(resolver
                .process_top_level(&case, &DeclarationScope::default())
                .is_ok());
        }
    }
}
