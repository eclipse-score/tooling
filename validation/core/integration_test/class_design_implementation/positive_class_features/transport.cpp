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

namespace vehicle
{
struct Piston
{
    int id;
};

enum class Mode
{
    Off = 0,
    On = 1,
};

template <typename T>
class Box
{
    public:
        using Value = T;
        template <typename U = T>
        using Rebind = U;
};

struct Engine
{
    using Speed = std::uint8_t;
    template <typename T = int>
    using Value = T;
    template <typename T, typename Extra>
    using Pointer = T*;
    template <typename... Args>
    using Pack = int;
    template <typename T>
    using Unconstrained = int;

    int speed;
    static int instance_count;
    Piston piston;

    void start(int mode);
    void configure(int mode, int force);
    Speed current_speed();
    static void Reset();

  private:
    // NOTE: this is not part of the puml file but the test still passes
    // since we want to be able to ommit implementation details
    int status;
    void calibrate();
    int implementation_detail;
};
}  // namespace vehicle
