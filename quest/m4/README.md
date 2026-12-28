# Additive native stdlib, runtime hardening, FFI ergonomics, and AVX-512 intrinsics

## Goal

Land strictly zero-axiom, fully proved native-`.rt` improvements from the community audit that directly power `kixel-ai/rattle2` (`snek`), `moq`, `kodecs`, and `klaw`: `library/heap` VMA/reuse and `std::net` DNS/O3 runtime hardening, `Condvar::wait_timeout` and strengthened `core`/`alloc`/`std` contracts, `#[repr(C)]`/`#[repr(packed)]`/`include_bytes!` plus native-`.rt` parser fixes, and proved AVX-512 IFMA/VBMI intrinsics.

Non-goals: adding unproved stdlib modules (`read_volatile`/`write_volatile`, `std::process::Command`), Rust-dialect (`.rs`) compatibility adapters, or non-x86-64 verified ISA backends.
