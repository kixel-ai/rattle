# Additive native stdlib, runtime hardening, FFI ergonomics, process spawning, and AVX-512 `asm fn`

## Goal

Land strictly zero-axiom, fully proved native-`.rt` improvements that power `kixel-ai/rattle2` (`snek`), `moq`, `kodecs`, and `klaw`: `library/heap` VMA/reuse and `std::net` DNS/O3 runtime hardening, `Condvar::wait_timeout` and strengthened `core`/`alloc`/`std` contracts, [allocator-generic strings, maps and sets](/quest/m4/allocator-generic-maps-and-sets.md), single-allocation `RawMap` (`HashMap`), narrow modeled external-child `std::process::Command`, `#[repr(C)]`/`#[repr(packed)]`/`include_bytes!` plus native-`.rt` parser fixes, and already-proved community AVX-512 IFMA/VBMI/VBMI2 `asm fn` instructions.

This milestone does **not** depend on `m3` (`standalone-rattle-releases.md`, which waits externally on `kixel-ai/rattle2`): `m4` quests are independently runnable whenever `m3` is waiting.

Non-goals: adding unmodeled `volatile` (`read_volatile`/`write_volatile`), general `fork()`, or unproved stdlib modules, Rust-dialect (`.rs`) compatibility adapters, or non-x86-64 verified ISA backends.
