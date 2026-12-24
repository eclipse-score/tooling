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

    port def SampleLibraryAPI :> PublicApiPortSCORE;
    port def PlatformAPI :> PublicApiPortSCORE;

    part def SampleSeooc :> SEooCSCORE {
        // Ordinary typing means the SEooC provides this public interface.
        port sampleLibraryApi : SampleLibraryAPI;

        // Conjugated typing means the SEooC requires this interface from its environment.
        port requiredPlatformApi : ~PlatformAPI;
    }

    part safety_software_seooc_example : SampleSeooc;
}
