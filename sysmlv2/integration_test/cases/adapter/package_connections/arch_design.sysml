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

package PackageConnectionExample {
    private import SCOREArchitectureDefinitions::*;
    port def API :> InternalApiPortSCORE;
    part def Provider :> UnitSCORE {
        port api : API;
    }
    part def Consumer :> UnitSCORE {
        port api : ~API;
    }
    package Nested {
        connect provider.api to consumer.api;
        part provider : Provider;
        part consumer : Consumer;
    }
}
