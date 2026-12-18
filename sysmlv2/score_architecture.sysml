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
    metadata def Visualization {
        attribute group : ScalarValues::String;
    }

    metadata def Lobster {
        attribute type : ScalarValues::String;
        attribute ID : ScalarValues::String;
        attribute 'package' : ScalarValues::String;
    }

    abstract part def ArchitectureDesignSCORE;

    abstract part def ArchitectureElementSCORE;
    abstract part def SEooCSCORE :> ArchitectureElementSCORE;
    abstract part def ComponentSCORE :> ArchitectureElementSCORE;
    abstract part def UnitSCORE :> ArchitectureElementSCORE;

    port def ArchitecturePortSCORE;
    abstract port def PublicApiPortSCORE :> ArchitecturePortSCORE {
        @Visualization { group = "Public API"; }
        @Lobster { type = "anchor"; }
    }
    abstract port def InternalApiPortSCORE :> ArchitecturePortSCORE {
        @Visualization { group = "Internal API"; }
    }
}
