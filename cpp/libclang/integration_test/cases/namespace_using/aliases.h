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

#ifndef SCORE_TOOLING_NAMESPACE_USING_ALIASES_H
#define SCORE_TOOLING_NAMESPACE_USING_ALIASES_H

#include <sys/types.h>

#include <cstdint>
#include <map>
#include <scoped_allocator>
#include <string>
#include <unordered_map>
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
template <typename T>
using Element = typename T::type;
}

using GlobalAlias = int;
namespace other {
using UserPermissions = int;
}

namespace score::memory::shared {
template <typename T = std::vector<std::vector<unsigned long>>>
using NestedDefault = T;
template <typename... Ts>
using TypePack = std::variant<Ts...>;
template <int N, template <typename> class C>
using MixedParameters = C<int>;
template <template <typename T = std::vector<std::vector<unsigned long>>> class C>
using NestedTemplateDefault = C<>;
template <typename... Ts, typename T = std::variant<Ts...>>
void default_expansion(T);
template <template <typename... Ts> class C>
using NestedTypePack = C<>;
}

namespace score::memory::shared {
typedef int NamespaceCount;
}
typedef int GlobalCount;

extern "C" {
typedef int GlobalCCount;
using GlobalCAlias = int;
extern "C++" {
typedef int GlobalNestedLinkageCount;
}
}

namespace score::memory::shared {
extern "C" {
typedef int NamespaceCCount;
using NamespaceCAlias = int;
extern "C" {
typedef int NamespaceNestedLinkageCount;
}
}
}

#endif
