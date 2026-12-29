// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! `antt`, as ../../../../antt/crates/antt has it, but with what the image replaces.

mod allocator;
mod memory;

#[global_allocator]
static ALLOCATOR: allocator::Allocator = allocator::Allocator;

fn main() -> std::process::ExitCode {
    antt_cli::run(None)
}
