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

    part def SampleComponent :> ComponentSCORE;

    part component_example : SampleComponent {
        port def InternalInterface :> InternalApiPortSCORE;

        part def Unit1 :> UnitSCORE {
            port requiredInternalApi : ~InternalInterface;
        }

        part def Unit2 :> UnitSCORE {
            port providedInternalApi : InternalInterface;
        }

        part unit_1 : Unit1;
        part unit_2 : Unit2;

        connect unit_2.providedInternalApi to unit_1.requiredInternalApi;
    }
}
