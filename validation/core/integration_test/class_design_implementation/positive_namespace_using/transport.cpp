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

#include <sys/types.h>

#include <cstdint>
#include <map>
#include <scoped_allocator>
#include <string>
#include <unordered_map>
#include <utility>
#include <variant>
#include <vector>

namespace score::os {
class Acl {
public:
	enum class Permission : std::int32_t { kExecute, kRead, kWrite };
};
}

namespace safecpp {
template <typename CharT> struct char_traits_wrapper;
}

namespace score::memory::shared {
template <typename T> class PolymorphicOffsetPtrAllocator;

namespace permission {
struct WorldReadable {};
struct WorldWritable {};
using UserPermissionsMap = std::unordered_map<score::os::Acl::Permission, std::vector<uid_t>>;
using UserPermissions = std::variant<UserPermissionsMap, WorldReadable, WorldWritable>;
}

template <typename T>
using Vector = std::vector<T, std::scoped_allocator_adaptor<score::memory::shared::PolymorphicOffsetPtrAllocator<T>>>;

template <typename CharT, typename Traits = typename safecpp::char_traits_wrapper<CharT>::traits_type>
using BasicString = std::basic_string<CharT, Traits, score::memory::shared::PolymorphicOffsetPtrAllocator<CharT>>;
template <typename K, typename V, typename Comp = std::less<K>>
using Map = std::map<K, V, Comp, std::scoped_allocator_adaptor<PolymorphicOffsetPtrAllocator<typename std::map<K, V>::value_type>>>;
template <typename T, typename Extra>
using Element = typename T::type;
template <typename K, typename V, typename P = std::pair<K,V>>
using Pair = P;
}

namespace packaged {
using Size = int;
template <typename T, class Alloc = std::allocator<T>>
using Buffer = std::vector<T, Alloc>;
}
