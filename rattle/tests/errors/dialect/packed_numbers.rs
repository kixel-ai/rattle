// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

/// `core` has no type yet that holds a number's bytes where the number itself can't lie.
#[repr(C, packed)]
pub struct Message {
    kind: u8,
    length: u32,
}

#[repr(C, packed(4))]
pub struct Wide(u32, f64);
