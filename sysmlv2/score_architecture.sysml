// *******************************************************************************
// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache License Version 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0
//
// SPDX-License-Identifier: Apache-2.0
// *******************************************************************************

package SCOREArchitectureDefinitions {
    // Optional root container for an architecture design.
    abstract part def ArchitectureDesignSCORE;

    // Classification bases for concrete SEooC, component, and unit definitions.
    abstract part def ArchitectureElementSCORE;
    abstract part def SEooCSCORE :> ArchitectureElementSCORE;
    abstract part def ComponentSCORE :> ArchitectureElementSCORE;
    abstract part def UnitSCORE :> ArchitectureElementSCORE;

    // Classification bases for concrete public and internal port contracts.
    abstract port def ArchitecturePortSCORE;
    abstract port def PublicApiPortSCORE :> ArchitecturePortSCORE;
    abstract port def InternalApiPortSCORE :> ArchitecturePortSCORE;
}
