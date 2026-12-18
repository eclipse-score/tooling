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

pub mod call_label_generated {
    pub use call_fbs::call_label;
    pub use call_fbs::call_label::*;
}
pub use type_fbs as type_description_generated;
#[rustfmt::skip]
mod sequence_diagram_generated;
pub mod sequence_metamodel {
    pub use super::sequence_diagram_generated::sequence_metamodel::*;
    pub use call_fbs::call_label::*;
}
