// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

//! It shows the traits of `held` to a crate that doesn't depend on that.

pub use held::{Reset, Sink};

struct Sum(u8);

impl Sink for Sum {
    fn put(&self, first: u8, second: u8) -> u8 {
        self.0 + first * second
    }
}

pub fn sink(start: u8) -> Box<dyn Sink> {
    Box::new(Sum(start))
}

pub fn counter(start: u8) -> Box<dyn Reset> {
    Box::new(start)
}

pub fn put_here(sink: Box<dyn Sink>) -> u8 {
    sink.put(5, 6)
}
