// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

//! What `../main.rs` gathers, without the object that `rattle imports` writes, since that is for x86-64.
//! The program that links this has its own `main`, and libc's copies and fills of memory.

#[cfg(not(target_os = "macos"))]
mod allocator;

#[path = "antt.shims"]
mod shims;

#[cfg(not(target_os = "macos"))]
#[global_allocator]
static ALLOCATOR: allocator::Allocator = allocator::Allocator;

// Apple's pthread-backed synchronization primitives can allocate while their first mutex is
// initialized. The image allocator itself uses those mutexes, so using it as the global allocator
// would recurse during startup on Darwin. libc's allocator is the stable choice for this target.
#[cfg(target_os = "macos")]
#[global_allocator]
static ALLOCATOR: ::std::alloc::System = ::std::alloc::System;

/// Exposes the cache identity to the bootstrap fixture. This keeps the end-to-end Darwin check
/// honest: the C executable itself must have an LC_UUID that AnTT can read.
#[repr(C)]
pub struct ByteSlice(*const u8, usize);

#[unsafe(no_mangle)]
pub extern "C" fn rattle_antt_kernel_build() -> ByteSlice {
    let build = ::antt_elab::artifact::kernel_build();
    ByteSlice(build.as_ptr(), build.len())
}

/// Runs a small facade check in the caller's cache directory. A second invocation with the same
/// executable and source must load the `.oantt` artifact written by the first one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rattle_antt_check(cache: *const u8, cache_len: usize) -> bool {
    let cache = unsafe { ::core::slice::from_raw_parts(cache, cache_len) };
    let Ok(cache) = ::core::str::from_utf8(cache) else { return false };

    let source = ::std::path::Path::new(cache).join("source");
    if ::std::fs::create_dir_all(&source).is_err()
        || ::std::fs::write(
            source.join("Lib.antt"),
            "from Prim.Native.Nat use ℕ\npub zero : ℕ\nzero = 0\n",
        )
        .is_err()
    {
        return false;
    }
    let mut project = ::antt_facade::Project::for_rattle();
    project.add_folder("Fixture", source.to_str().unwrap_or(""));
    project.check_whole("Fixture");
    ::antt_facade::check(project, cache, 1).is_accepted()
}
