// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! An antt command-line driver for build-time PGO of the static library.

#[cfg(all(not(target_os = "macos"), target_arch = "x86_64"))]
#[path = "../memory.rs"]
mod memory;
#[cfg(not(target_os = "macos"))]
#[path = "../allocator.rs"]
mod allocator;

#[cfg(not(target_os = "macos"))]
#[global_allocator]
static ALLOCATOR: allocator::Allocator = allocator::Allocator;

fn main() -> std::process::ExitCode {
    antt_cli::run(None)
}
