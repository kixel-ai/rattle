// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

//! Impls for pointers that only pass each call on.

pub trait Sink {
    fn put(&self, first: u8, second: u8) -> u8;
}

impl<T: ?Sized + Sink> Sink for Box<T> {
    fn put(&self, first: u8, second: u8) -> u8 {
        (**self).put(first, second)
    }
}

impl<T: ?Sized + Sink> Sink for &T {
    fn put(&self, first: u8, second: u8) -> u8 {
        (**self).put(first, second)
    }
}

impl Sink for str {
    fn put(&self, first: u8, _second: u8) -> u8 {
        first
    }
}

pub trait Reset {
    fn put_back(&mut self) -> u8;
}

impl<T: ?Sized + Reset> Reset for Box<T> {
    fn put_back(&mut self) -> u8 {
        (**self).put_back()
    }
}

impl Reset for u8 {
    fn put_back(&mut self) -> u8 {
        std::mem::replace(self, 0)
    }
}
