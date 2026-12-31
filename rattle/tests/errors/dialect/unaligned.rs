// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Message {
    kind: u8,
    length: u32,
}

#[repr(C, packed(2))]
pub struct Pair(u8, u64);

#[repr(packed)]
#[derive(Debug)]
pub struct Shown(u32);

#[repr(packed)]
#[derive(PartialEq)]
pub struct Compared {
    number: f64,
}

fn shared(it: &Message) -> &u32 {
    &it.length
}

fn unique(it: &mut Message) {
    let length = &mut it.length;
    *length = 1;
}

fn by_method(it: Message) -> u32 {
    it.length.clone()
}

fn by_macro(it: Message) {
    println!("{}", it.length);
}

/// The closure borrows the whole struct, so this is fine.
fn by_closure(it: Message) -> u32 {
    let read = || it.length;
    read()
}

fn by_binding(it: &Message) -> u32 {
    let Message { length, .. } = it;
    *length
}

fn by_position(it: Pair) -> u64 {
    match it {
        Pair(_, ref number) => *number,
    }
}

fn by_literal(it: Message) -> bool {
    matches!(it, Message { length: 3, .. })
}

fn updated(it: &mut Message) {
    it.length += 1;
}

fn assigned(it: Pair) {
    let mut number = 0;
    Pair(_, number) = it;
}

fn aligned(it: &Pair) -> &u8 {
    &it.0
}

fn by_ref(mut it: Message) {
    let ref mut length = it.length;
    *length = 5;
    let ref annotated: u32 = it.length;
}

fn by_arm(it: Message) -> u32 {
    match it.length {
        0 => 0,
        ref number => *number,
    }
}

fn by_test(it: Message) -> u32 {
    if let ref number @ 1..=9 = it.length { *number } else { 0 }
}

/// These bind copies, which are aligned.
fn copied(it: Message) -> u32 {
    let ref copy = { it.length };
    match it.length {
        number => number + *copy,
    }
}
