// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

//! Calls that go past another crate's impl for a pointer, to what the pointer holds.

use between::{Reset, Sink, counter, put_here, sink};

fn main() {
    let boxed = sink(1);
    println!("{} {}", boxed.put(2, 3), put_here(sink(2)));

    let text: Box<str> = "text".into();
    println!("{} {}", text.put(4, 5), (&&*text).put(6, 7));

    let mut count = counter(8);
    println!("{} {}", count.put_back(), count.put_back());
}
