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

use diagnostics::ToolError;

use crate::{class, component, invalid, model, Architecture, Library};

/// Converts SysML source using both projections.
pub fn adapt(source: &str, library: Library, file: &str) -> Result<Architecture, ToolError> {
    adapt_sources(vec![(file.to_owned(), source.to_owned())], library)
}

/// Converts named source files together using both projections.
pub fn adapt_sources(
    sources: Vec<(String, String)>,
    library: Library,
) -> Result<Architecture, ToolError> {
    adapt_designs(sources.clone(), sources, library)
}

/// Resolves both design groups once, then projects each group's entry points.
pub fn adapt_designs(
    component_design: Vec<(String, String)>,
    api_design: Vec<(String, String)>,
    library: Library,
) -> Result<Architecture, ToolError> {
    let component_files: HashSet<_> = component_design
        .iter()
        .map(|(file, _)| file.clone())
        .collect();
    let api_files: HashSet<_> = api_design.iter().map(|(file, _)| file.clone()).collect();
    let mut sources = component_design;
    let mut filenames = HashMap::new();
    for (file, text) in &sources {
        if filenames.insert(file.clone(), text.clone()).is_some() {
            return Err(invalid(format!("Duplicate SysML source filename {file:?}")));
        }
    }
    let mut api_seen = HashSet::new();
    for (file, text) in api_design {
        if !api_seen.insert(file.clone()) {
            return Err(invalid(format!("Duplicate SysML source filename {file:?}")));
        }
        if let Some(previous) = filenames.get(&file) {
            if previous != &text {
                return Err(invalid(format!(
                    "Conflicting SysML source contents for {file:?}"
                )));
            }
        } else {
            filenames.insert(file.clone(), text.clone());
            sources.push((file, text));
        }
    }
    let mut model = model::Model::new(sources, library)?;
    model.validate()?;
    let components = if component_files.is_empty() {
        HashMap::new()
    } else {
        component::convert(&mut model, &component_files)?
    };
    let api = class::convert(&mut model, &api_files)?;
    if components.is_empty() && api.entities.is_empty() {
        return Err(invalid("SysML contains no supported architecture elements"));
    }
    Ok(Architecture {
        name: None,
        components,
        warnings: model.warnings,
        api,
    })
}
