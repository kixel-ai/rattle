# Additive native stdlib, runtime hardening, FFI ergonomics, process spawning, and AVX-512 `asm fn`

## Goal

Land strictly zero-axiom, fully proved native-`.rt` improvements that power `kixel-ai/rattle2` (`snek`), `moq`, `kodecs`, and `klaw`, finish removing legacy layers, and begin self-hosting the proof kernel: `library/heap` VMA/reuse and `std::net` DNS/O3 runtime hardening, `Condvar::wait_timeout` and strengthened `core`/`alloc`/`std` contracts, single-allocation `RawMap` (`HashMap`), narrow modeled external-child `std::process::Command`, `#[repr(C)]`/`#[repr(packed)]`/`include_bytes!` plus native-`.rt` parser fixes, already-proved community AVX-512 IFMA/VBMI/VBMI2 `asm fn` instructions, full `#![dialect(Rust)]`/`lang/rust` deletion (after PR `#85` and `m2` migrations), burning all 12 stdlib `unproved` modules down to 0 with a mechanical `//library/...` ban, and building the foundational proved native-Rattle AnTT core kernel crate.

This milestone does **not** depend on `m3` (`standalone-rattle-releases.md`, which waits externally on `kixel-ai/rattle2`): `m4` quests are independently runnable whenever `m3` is waiting.

Non-goals: adding unmodeled `volatile` (`read_volatile`/`write_volatile`), general `fork()`, or unproved stdlib modules, Rust-dialect (`.rs`) compatibility adapters, or non-x86-64 verified ISA backends.

## Plan

Decided 2026-12-29 (orchestrator): ✅ land linear leveled guards and unconditional `Passes` in [PR #135](https://github.com/kixel-ai/rattle/pull/135), and stream `Display::fmt`/`Debug::fmt` without gathering a `String` in its own quest, [`stream-display-and-debug-into-writers.md`](/quest/m4/stream-display-and-debug-into-writers.md), since that needs a hand-proved erased writer (rejected: one PR for both; making `fmt` generic over the writer).
