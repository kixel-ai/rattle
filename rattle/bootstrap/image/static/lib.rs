// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! What `../main.rs` gathers, without the object that `rattle imports` writes, since that is for x86-64.
//! The program that links this has its own `main`, and libc's copies and fills of memory.

mod allocator;

#[path = "antt.shims"]
mod shims;

#[global_allocator]
static ALLOCATOR: allocator::Allocator = allocator::Allocator;
