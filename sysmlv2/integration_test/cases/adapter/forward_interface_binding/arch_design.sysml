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

private import SCOREArchitectureDefinitions::*;

part sys {
    part consumer {
        port req : ~provider::Svc;
    }
    part provider {
        port def Svc :> InternalApiPortSCORE;
        port p : Svc;
    }
    connect consumer.req to provider.p;
}
