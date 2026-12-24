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

package SeoocArchitecture {
    private import SCOREArchitectureDefinitions::*;

    part def SampleUnit :> UnitSCORE;

    part def NestedComponent :> ComponentSCORE {
        part unit : SampleUnit;
    }

    part def SampleComponent :> ComponentSCORE {
        part sub_component_example : NestedComponent;
    }

    part def SampleSeooc :> SEooCSCORE {
        part component_example : SampleComponent;
    }

    part def SampleSeoocArchitecture :> ArchitectureDesignSCORE {
        part safety_software_seooc_example : SampleSeooc;
    }

    part sample : SampleSeoocArchitecture;
}
