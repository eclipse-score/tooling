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
use std::path::{Path, PathBuf};

use clang::{Entity, EntityKind};
use class_diagram::NamespaceTypeAlias;

use crate::callable_declaration::CallableTemplateDefaults;
use crate::clang_adapter::class_collection::{classify_class, ClassCollectionDecision};
use crate::clang_adapter::scope::namespace_id;
use crate::clang_adapter::source_filter;
use crate::class_visitor::{parse_type_alias, ClassVisitor};
use crate::context::{CallableDeclarationKey, SourceEntityKey, VisitContext};
use crate::enum_visitor::EnumVisitor;
use crate::function_visitor::FunctionVisitor;

/// Visitor interface for AST handlers that only depend on the shared output
/// context and the current entity.
///
/// Visitors that require per-traversal state should use an explicit entry point
/// instead of implementing this trait.
pub trait AstVisitor {
    fn visit(ctx: &mut VisitContext, entity: Entity);
}

/// Per-parser-execution cache for source-file contents.
///
/// The driver owns this temporary traversal state and shares it between
/// visitors for all translation units in one parser execution.
#[derive(Default)]
pub struct SourceFileCache {
    files: HashMap<PathBuf, Option<Vec<u8>>>,
}

pub(crate) fn normalize_source_identity_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

impl SourceFileCache {
    /// Returns source bytes, loading each path at most once during traversal.
    pub(crate) fn get(&mut self, path: &Path) -> Option<&[u8]> {
        self.files
            .entry(normalize_source_identity_path(path))
            .or_insert_with(|| std::fs::read(path).ok())
            .as_deref()
    }
}

pub struct Visitor<'a> {
    ctx: &'a mut VisitContext,
    template_defaults: Option<&'a mut CallableTemplateDefaults>,
    source_files: &'a mut SourceFileCache,
    seen_free_function_declarations: &'a mut HashSet<CallableDeclarationKey>,
    seen_method_declarations: &'a mut HashSet<CallableDeclarationKey>,
    seen_function_definitions: &'a mut HashSet<SourceEntityKey>,
}

impl<'a> Visitor<'a> {
    pub fn new(
        ctx: &'a mut VisitContext,
        source_files: &'a mut SourceFileCache,
        seen_free_function_declarations: &'a mut HashSet<CallableDeclarationKey>,
        seen_method_declarations: &'a mut HashSet<CallableDeclarationKey>,
        seen_function_definitions: &'a mut HashSet<SourceEntityKey>,
    ) -> Self {
        Self {
            ctx,
            template_defaults: None,
            source_files,
            seen_free_function_declarations,
            seen_method_declarations,
            seen_function_definitions,
        }
    }

    /// Accumulates template defaults from declarations otherwise removed by deduplication.
    pub fn with_template_defaults(mut self, defaults: &'a mut CallableTemplateDefaults) -> Self {
        self.template_defaults = Some(defaults);
        self
    }

    pub fn visit(&mut self, entity: Entity) {
        self.visit_recursive(entity, None);
        ClassVisitor::resolve_relationships(self.ctx);
    }

    fn visit_recursive<'tu>(&mut self, entity: Entity<'tu>, traversal_parent: Option<Entity<'tu>>) {
        if source_filter::is_excluded_entity(&entity) {
            return;
        }

        match entity.get_kind() {
            EntityKind::ClassDecl
            | EntityKind::StructDecl
            | EntityKind::ClassTemplate
            | EntityKind::ClassTemplatePartialSpecialization => {
                let collection = classify_class(&entity);
                ClassVisitor::visit(self.ctx, entity);
                if !matches!(collection, ClassCollectionDecision::Collect(_)) {
                    // Returning only from ClassVisitor would still visit members
                    // and nested types owned by the discarded instantiation.
                    return;
                }
            }
            EntityKind::EnumDecl => EnumVisitor::visit(self.ctx, entity),
            EntityKind::TypeAliasDecl | EntityKind::TypedefDecl => {
                // libclang reports the namespace as both semantic and lexical parent.
                let alias_template = traversal_parent
                    .filter(|parent| parent.get_kind() == EntityKind::TypeAliasTemplateDecl);
                let mut parent = entity.get_semantic_parent();
                // Alias templates and linkage specifications do not introduce an alias scope.
                while parent.is_some_and(|parent| {
                    matches!(
                        parent.get_kind(),
                        EntityKind::TypeAliasTemplateDecl | EntityKind::LinkageSpec
                    )
                }) {
                    parent = parent.and_then(|parent| parent.get_semantic_parent());
                }
                if parent.is_some_and(|parent| {
                    parent.get_kind() == EntityKind::Namespace
                        || parent == entity.get_translation_unit().get_entity()
                }) {
                    if let Some(type_alias) = parse_type_alias(&entity, alias_template.as_ref()) {
                        let alias = NamespaceTypeAlias {
                            type_alias,
                            enclosing_namespace_id: namespace_id(&entity),
                        };
                        self.ctx.namespace_type_aliases.insert(alias);
                    }
                }
            }
            EntityKind::FunctionDecl
            | EntityKind::FunctionTemplate
            | EntityKind::Method
            | EntityKind::Constructor
            | EntityKind::Destructor
            | EntityKind::ConversionFunction => {
                FunctionVisitor::visit_with_state(
                    self.ctx,
                    self.template_defaults.as_deref_mut(),
                    self.source_files,
                    self.seen_free_function_declarations,
                    self.seen_method_declarations,
                    self.seen_function_definitions,
                    entity,
                );
            }
            _ => {}
        }

        for child in entity.get_children() {
            self.visit_recursive(child, Some(entity));
        }
    }
}
