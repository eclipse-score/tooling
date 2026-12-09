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

namespace outer {
template <class T> using Choice = T;
template <class T> using OuterOnly = T;
template <class T> struct Owner { using Nested = T; };
struct Fixed { using Alias = int; };
namespace inner {
namespace renamed = outer;
template <class T> using Choice = T*;

template <class T, class = Choice<T>, class = renamed::Choice<T>,
          class = outer::Choice<T>, class = ::outer::Choice<T>,
          class = Choice<renamed::Choice<T>>,
          class = OuterOnly<T>, class = typename T::Missing,
          class = typename renamed::Owner<T>::Nested, class = Fixed::Alias,
          class = typename renamed::Owner<int>::Nested>
void probe();

template <template <class> class Choice, class T, class = Choice<T>>
void template_shadow();

template <class Choice, class = Choice>
void type_shadow();
}
}
