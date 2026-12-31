// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

const HALF: isize = 1 << 30;

#[repr(C)]
enum Written {
    Lowest = -(1 << 31),
    TooHigh = 1 << 31,
}

#[repr(C)]
enum Computed {
    Highest = HALF - 1 + HALF,
    TooLow = -HALF - HALF - 1,
}
