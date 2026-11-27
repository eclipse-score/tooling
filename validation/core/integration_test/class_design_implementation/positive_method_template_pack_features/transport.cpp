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

#include <vector>

namespace ara
{
namespace core
{
struct InstanceSpecifier
{
};
}  // namespace core
}  // namespace ara

class DiagnosticJobCollectionBuilder
{
  public:
    template <typename DiagnosticJobType, typename... DiagnosticJobConstructorArgumentTypes>
    void With(ara::core::InstanceSpecifier, DiagnosticJobConstructorArgumentTypes...);

    template <typename DiagnosticJobType, typename... DiagnosticJobConstructorArgumentTypes>
    DiagnosticJobType Build(::ara::core::InstanceSpecifier, DiagnosticJobConstructorArgumentTypes...);

    template <typename T = int> void Defaulted();
    template <class T = double> void ImplementationDefault();
    template <typename T = int, typename Extra = void> void Prefix();
    template <typename T = std::vector<std::vector<int>>> void Nested();
};
