// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

const THREE: i32 = 3;

#[repr(C)]
enum Alone {
    Three = THREE as isize,
    Four = THREE + 1,
}

#[repr(C, i32)]
enum Beside {
    Three = THREE,
    Four = THREE as isize + 1,
}
