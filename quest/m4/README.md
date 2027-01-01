# Additive native stdlib, runtime hardening, FFI ergonomics, and process spawning

## Goal

Land strictly zero-axiom, fully proved native-`.rt` improvements that power `kixel-ai/rattle2` (`snek`), `moq`, `kodecs`, and `klaw`: runtime/net/DNS/fs/fmt/Condvar hardening, linear leveled locks and streaming `Display`/`Debug` formatting (`#183`, once `#224` lands), narrow modeled external-child `std::process::Command`, `#[repr(C)]`/`#[repr(packed)]`/`include_bytes!` plus packed-field ergonomics (`#43`) and native-`.rt` parser fixes, typed `BorrowedFd` APIs, and >250k-scalar O(1) static arrays.

Non-goals: adding unmodeled `volatile` (`read_volatile`/`write_volatile`), general `fork()`, unproved stdlib modules, Rust-dialect (`.rs`) compatibility adapters, or non-x86-64 verified ISA backends.
