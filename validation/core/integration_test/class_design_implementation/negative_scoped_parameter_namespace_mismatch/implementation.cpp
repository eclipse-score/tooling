/********************************************************************************
 * Copyright (c) 2026 Contributors to the Eclipse Foundation
 *
 * See the NOTICE file(s) distributed with this work for additional
 * information regarding copyright ownership.
 *
 * This program and the accompanying materials are made available under the
 * terms of the Apache License Version 2.0 which is available at
 * https://www.apache.org/licenses/LICENSE-2.0
 *
 * SPDX-License-Identifier: Apache-2.0
 ********************************************************************************/

namespace vehicle
{
namespace storage
{
struct Payload
{
    int value;
};
}

namespace transport
{
struct Payload
{
    int value;
};
}

namespace core
{
using storage::Payload;

class Manager
{
  public:
    void Store(::vehicle::transport::Payload& data);
    void StoreRootDot(Payload& data);
    void StoreRootColon(Payload& data);
};
}
}
