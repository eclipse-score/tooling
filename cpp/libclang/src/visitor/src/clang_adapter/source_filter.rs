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

use std::sync::OnceLock;

use clang::{Entity, Type};

use crate::clang_adapter::scope::namespace_id;

const SYSTEM_HEADER_PREFIXES: &[&str] = &["/usr/include", "/usr/local/include", "/opt/"];
const SYSTEM_HEADER_SUBSTRINGS: &[&str] = &["/gcc/"];
const EXTERNAL_DEP_PATH_SUBSTRINGS: &[&str] = &["/external/", "external/", "_virtual_includes/"];
const VIRTUAL_INCLUDES_SUBSTRING: &str = "_virtual_includes/";
const EXCLUDED_TOP_LEVEL_NAMESPACES: &[&str] = &["std", "__gnu_cxx"];

static SOURCE_ROOTS: OnceLock<Vec<String>> = OnceLock::new();

/// Sets the Bazel repository roots (e.g. `external/my_module+`) of the analyzed
/// targets; paths below them are not external even though they contain `external/`.
/// Only the first call takes effect.
pub fn set_source_roots(roots: Vec<String>) {
    let roots = roots
        .into_iter()
        .map(|root| root.trim_end_matches('/').to_owned())
        .filter(|root| !root.is_empty())
        .collect();
    let _ = SOURCE_ROOTS.set(roots);
}

fn is_below_source_root(path: &str, roots: &[String]) -> bool {
    roots.iter().any(|root| {
        let root_dir = format!("{root}/");
        path.starts_with(&root_dir) || path.contains(&format!("/{root_dir}"))
    })
}

/// Returns whether a path belongs to a system header location.
pub(crate) fn is_system_header_path(path: &str) -> bool {
    SYSTEM_HEADER_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
        || SYSTEM_HEADER_SUBSTRINGS
            .iter()
            .any(|fragment| path.contains(fragment))
}

/// Returns whether a path belongs to a Bazel external dependency, i.e. a
/// repository other than the configured source roots.
pub fn is_external_dependency_path(path: &str) -> bool {
    is_external_dependency_path_with_roots(path, SOURCE_ROOTS.get().map_or(&[], Vec::as_slice))
}

fn is_external_dependency_path_with_roots(path: &str, source_roots: &[String]) -> bool {
    if !path.contains(VIRTUAL_INCLUDES_SUBSTRING) && is_below_source_root(path, source_roots) {
        return false;
    }
    EXTERNAL_DEP_PATH_SUBSTRINGS
        .iter()
        .any(|fragment| path.contains(fragment))
        || (path.contains("bazel-out/") && path.contains("/external/"))
}

/// Returns whether a path belongs to a header that is outside the parsed model.
pub(crate) fn is_external_or_system_path(path: &str) -> bool {
    is_system_header_path(path) || is_external_dependency_path(path)
}

/// Returns whether an entity is outside the source model's analysis boundary.
pub(crate) fn is_excluded_entity(entity: &Entity) -> bool {
    let Some(location) = entity.get_location() else {
        return false;
    };

    let (file, ..) = location.get_presumed_location();
    is_external_or_system_path(&file) || is_excluded_namespace(namespace_id(entity).as_deref())
}

/// Returns whether a type's declaration belongs to an external or system header.
pub(crate) fn is_declared_in_external_or_system_header(ty: &Type) -> bool {
    ty.get_declaration()
        .and_then(|declaration| declaration.get_location())
        .map(|location| {
            let (path, ..) = location.get_presumed_location();
            is_external_or_system_path(&path)
        })
        .unwrap_or(false)
}

/// Returns whether an entity namespace should be excluded from the parsed model
/// even when the source file is part of the workspace.
pub(crate) fn is_excluded_namespace(namespace: Option<&str>) -> bool {
    let Some(namespace) = namespace else {
        return false;
    };

    let top_level_namespace = namespace.split("::").next().unwrap_or(namespace);
    EXCLUDED_TOP_LEVEL_NAMESPACES.contains(&top_level_namespace)
}

#[cfg(test)]
mod tests {
    use super::{
        is_excluded_namespace, is_external_dependency_path, is_external_dependency_path_with_roots,
        is_external_or_system_path, is_system_header_path,
    };

    #[test]
    fn classifies_system_header_paths() {
        for path in [
            "/usr/include/c++/v1/vector",
            "/usr/local/include/library/header.hpp",
            "/opt/sdk/include/api.hpp",
            "/toolchains/gcc/include/c++/vector",
        ] {
            assert!(is_system_header_path(path), "expected system path: {path}");
            assert!(is_external_or_system_path(path));
        }
    }

    #[test]
    fn classifies_bazel_external_dependency_paths() {
        for path in [
            "/workspace/external/flatbuffers/include/flatbuffers.h",
            "external/flatbuffers/include/flatbuffers.h",
            "/workspace/bazel-out/k8-fastbuild/bin/_virtual_includes/runtime/flatbuffers.h",
        ] {
            assert!(
                is_external_dependency_path(path),
                "expected external dependency path: {path}"
            );
            assert!(is_external_or_system_path(path));
        }
    }

    #[test]
    fn keeps_workspace_sources_in_the_model() {
        let path = "cpp/application/include/application/car.h";
        assert!(!is_system_header_path(path));
        assert!(!is_external_dependency_path(path));
        assert!(!is_external_or_system_path(path));
    }

    #[test]
    fn keeps_sources_below_a_source_root_in_the_model() {
        let roots = vec!["external/my_module+".to_owned()];
        for path in [
            "external/my_module+/lib/widget.cpp",
            "external/my_module+/lib/widget.h",
            "/proc/self/cwd/external/my_module+/lib/widget.h",
            "bazel-out/k8-fastbuild/bin/external/my_module+/lib/generated.h",
        ] {
            assert!(
                !is_external_dependency_path_with_roots(path, &roots),
                "expected source root path: {path}"
            );
        }
    }

    #[test]
    fn classifies_other_repositories_as_external_despite_a_source_root() {
        let roots = vec!["external/my_module+".to_owned()];
        for path in [
            "external/flatbuffers+/include/flatbuffers.h",
            "external/my_module+_extension/lib/widget.h",
            "bazel-out/k8-fastbuild/bin/external/my_module+/lib/_virtual_includes/lib/widget.h",
        ] {
            assert!(
                is_external_dependency_path_with_roots(path, &roots),
                "expected external dependency path: {path}"
            );
        }
    }

    #[test]
    fn excludes_standard_library_namespaces_even_for_workspace_sources() {
        assert!(is_excluded_namespace(Some("std")));
        assert!(is_excluded_namespace(Some("std::__1")));
        assert!(is_excluded_namespace(Some("__gnu_cxx")));
        assert!(is_excluded_namespace(Some("__gnu_cxx::__detail")));
    }

    #[test]
    fn keeps_project_namespaces_in_the_model() {
        assert!(!is_excluded_namespace(None));
        assert!(!is_excluded_namespace(Some("score::mw::com::impl")));
        assert!(!is_excluded_namespace(Some("amsr")));
    }
}
