// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! A thread local with nothing to drop can be read by the destructor of one that declares the use.

use std::cell::Cell;
use std::mem::MaybeUninit;

thread_local! {
    static ROOM: Cell<MaybeUninit<u32>> = const { Cell::new(MaybeUninit::uninit()) };
    #[uses(ROOM)]
    static GUARD: Guard = Guard;
}

struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        ROOM.with(|_| println!("room"));
    }
}

fn main() {
    let spawned = std::thread::spawn(|| {
        GUARD.with(|_| ());
        ROOM.with(|_| ());
    });
    spawned.join().unwrap();
}
