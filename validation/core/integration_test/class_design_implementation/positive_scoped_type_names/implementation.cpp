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

#include <cstdint>
#include <map>
#include <vector>

struct RootPayload {};

namespace score::mw::com::impl
{
namespace storage
{
struct EventDataStorage
{
    int value;
};
struct HiddenPayload
{
    int value;
};
}

namespace lola
{
template <typename T>
struct Owner {
    using pointer = T*;
    using Values = std::vector<T>;
};
enum class QualityType
{
    QM = 0,
    ASIL_B = 1,
};

class SkeletonMemoryManager
{
  public:
    using Count = std::uint8_t;
    using EventAlias = storage::EventDataStorage;

    storage::EventDataStorage& CreateEventDataInCreatedSharedMemory();
    QualityType SelectQuality();
    Count GetCount();
    void SetCount(Count count);
    void StoreData(storage::EventDataStorage data);
    const std::map<int, std::vector<storage::HiddenPayload>>& GetPayloads();
    void StorePayloads(const std::map<int, storage::HiddenPayload>& data);
    void StoreRootDot(::RootPayload& data);
    void StoreRootColon(::RootPayload& data);
    ::RootPayload& GetRootPayload();
    void StoreRootVector(const std::vector<::RootPayload*>& data);
    EventAlias alias_data;
    EventAlias GetAlias();
    void StoreAlias(EventAlias& data);
    std::vector<EventAlias> GetAliasVector();
    Owner<int>::pointer specialized_int;
    Owner<double>::pointer specialized_double;
    Owner<int>::Values values_int;
};
}
}
