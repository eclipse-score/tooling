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

namespace structured {

template <typename T>
struct Inner {};

template <typename T, typename Value, typename Policy = double>
struct Envelope {};

template <typename T, int Extent, int Capacity = 8>
struct Counted {};

template <typename T, bool Enabled = false>
struct Flagged {};

struct Consumer {
    using Payload = Envelope<Inner<int>, float>;

    Payload value;
    Counted<int, 4, 9> numeric;
    Flagged<int, true> flagged;
    const Payload* wrapped;
    const Payload& Read(const Payload& input);
    void Normalize(Payload value, Payload* ptr);
    void Cv(const volatile Payload* const volatile* input);
    int Select(Envelope<int, float> input);
    bool Select(Envelope<int, double> input);
    void Accept(Envelope<int, float> input);
};

int Select(Envelope<int, float> input);
bool Select(Envelope<int, double> input);
void Accept(Envelope<int, float> input);

}  // namespace structured
