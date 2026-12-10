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

//! Validation: `<<callback>>` declarations of the public API diagram are
//! interfaces with exactly one public `operator()` that a public API method
//! takes as a parameter.

use crate::models::{CallbackDeclarationIssue, PublicApiIndex};
use crate::results::{ErrorBuilder, ErrorCategory};
use crate::ValidationResult;

pub fn validate_public_api_callbacks(public_api: &PublicApiIndex) -> ValidationResult {
    let mut result = ValidationResult::default();
    for declaration in public_api.callbacks().declaration_issues() {
        let (rule, title, detail, fix) = match &declaration.issue {
            CallbackDeclarationIssue::NotAnInterface(entity_type) => (
                "public-api-callback.not-an-interface",
                "callback stereotype on an entity that is not an interface",
                format!(
                    "\"{}\" is declared as {entity_type:?}, but <<callback>> is only valid on an interface",
                    declaration.entity_id
                ),
                "declare the entity as an interface, or remove the <<callback>> stereotype",
            ),
            CallbackDeclarationIssue::MissingOperator => (
                "public-api-callback.missing-operator",
                "callback interface without a public operator()",
                format!(
                    "\"{}\" declares no public operator(), so its signature is unknown",
                    declaration.entity_id
                ),
                "declare the callable signature as a public operator() of the callback interface",
            ),
            CallbackDeclarationIssue::OverloadedOperator(count) => (
                "public-api-callback.overloaded-operator",
                "callback interface with several operator() overloads",
                format!(
                    "\"{}\" declares {count} public operator() overloads; a callback has one signature",
                    declaration.entity_id
                ),
                "keep a single public operator() or split the overloads into separate callback interfaces",
            ),
            CallbackDeclarationIssue::AmbiguousParameterType {
                method,
                parameter,
                candidates,
            } => (
                "public-api-callback.ambiguous-parameter-type",
                "callback parameter type is ambiguous",
                format!(
                    "parameter \"{parameter}\" of \"{method}\" names several callback interfaces: {}",
                    candidates.join(", ")
                ),
                "qualify the parameter type with its namespace, or rename one of the callback interfaces",
            ),
            CallbackDeclarationIssue::Unused => (
                "public-api-callback.unused",
                "callback interface is not used by any public API method",
                format!(
                    "no public API method takes \"{}\" as a parameter",
                    declaration.entity_id
                ),
                "add a public API method with a parameter of this callback type, or remove the interface",
            ),
        };
        let (source_file, source_line) = declaration.source_location.display();
        result.add_failure(
            ErrorBuilder::new(rule)
                .category(ErrorCategory::Interface)
                .at(&declaration.source_location)
                .title(format!("{title} \"{}\"", declaration.entity_id))
                .field("public API source file", format!("\"{source_file}\""))
                .field("public API source line", source_line.to_string())
                .field("detail", detail)
                .fix(fix)
                .build(),
        );
    }
    result
}

#[cfg(test)]
#[path = "test/public_api_callback_validator_test.rs"]
mod tests;
