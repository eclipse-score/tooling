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

//! Maps SysML source to shared component and class metamodels through the toolkit SDK.

mod adapter;
mod class;
mod component;
mod model;

use std::collections::HashMap;

use class_diagram::ClassDiagram;
use component_diagram::LogicComponent;
use diagnostics::{Finding, ToolError};

pub use adapter::{adapt, adapt_designs, adapt_sources};
pub use sysmlv2_transform::Library;

pub struct Architecture {
    pub name: Option<String>,
    pub api: ClassDiagram,
    pub components: HashMap<String, LogicComponent>,
    pub warnings: Vec<Finding>,
}

fn invalid(message: impl Into<String>) -> ToolError {
    ToolError::Input(message.into())
}
