# [L] Run main-thread thread-local destructors when main returns

## Goal

A value in a main-thread `thread_local!` is dropped once `main` returns, as a spawned thread's is, with no use after free and no axiom or unproved module. A destructor may print, and that output isn't lost.

Non-goals: running destructors on `process::exit` or after a panic.

## Plan

The settled plan was to call `os::thread_local::destroy_all()` in `std::rt::leave_main`. That is unsound, so it needs another place:

- `leave_main` runs inside the body of `main`, and `main` is a safe function that any code can call again. Inside `KEY.with(|value| thread::scope(|s| { s.spawn(|| read(value)); main() }))`, the inner `main` would drop `value` while the other thread reads it.
- The contract of [`destroy_all`](/rattle/library/os/specs/Local.antt) rules this out. `MayWindUp` asks for a thread with its whole share and every stage alive, and the thread can call no contract afterward. No contract of `main` or `leave_main` gives that, so the prover refuses the call.

`leave_main` turns off buffering before it returns, so what a later destructor prints needs no other flush.

## Waiting

- Maintainer: where should the main thread's destructors run, now that `leave_main` is ruled out?
  - Nowhere, and drop this quest (Recommended) - destructors are best effort by contract, the main thread skipping them is documented, and this adds nothing to the trusted base
  - In the entry path, after the outermost `main` has returned - it matches Rust on Linux, but MIR's machine, the claim about `main` and the backend's launch proof all have to model it, which changes the trusted base

## Related

- [Harden library/heap VMA limits, std::net DNS parsing, bounds diagnostics, and O3 runtime](/quest/m4/heap-vma-and-runtime-hardening.md) - also hardens runtime thread handling

## Hosts

- linux
- x86_64 - proves the library and compiler and runs the executable tests
