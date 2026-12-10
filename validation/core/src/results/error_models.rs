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

//! The tags validation puts on its findings.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCategory {
    Design,
    Class,
    Member,
    Implementation,
    Naming,
    Interface,
    Method,
    Coverage,
}

impl From<ErrorCategory> for &'static str {
    fn from(category: ErrorCategory) -> Self {
        match category {
            ErrorCategory::Design => "Design",
            ErrorCategory::Class => "Class",
            ErrorCategory::Member => "Member",
            ErrorCategory::Implementation => "Implementation",
            ErrorCategory::Naming => "Naming",
            ErrorCategory::Interface => "Interface",
            ErrorCategory::Method => "Method",
            ErrorCategory::Coverage => "Coverage",
        }
    }
}
