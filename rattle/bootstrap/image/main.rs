// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! Gathers what the compiler calls. Stage 1 writes the two files that this names.

#![no_main]

mod allocator;
// It is SSE2 and the string instructions of x86. Elsewhere libc's own functions stay.
#[cfg(target_arch = "x86_64")]
mod memory;

#[path = "antt.shims"]
mod shims;
#[path = "antt_source_stamp.rs"]
mod antt_source_stamp;

// Keep the AnTT source stamp in the linked compiler. The image's normal AnTT calls do not need
// this value at runtime, so without a used marker a linker may discard it and a stale image would
// be indistinguishable from one built from the current AnTT sources.
#[used]
static ANTT_SOURCE_STAMP: &[u8] = antt_source_stamp::SOURCE;

// This object has `main`, and a table of the shims.
#[link(name = "rattle.imports", kind = "static", modifiers = "+verbatim")]
unsafe extern "C" {}

#[global_allocator]
static ALLOCATOR: allocator::Allocator = allocator::Allocator;
