# [L] Run main-thread thread-local destructors when main returns

## Goal

A value in a main-thread `thread_local!` is dropped once `main` returns, as a spawned thread's is, with no use after free and no axiom or unproved module. A destructor may print, and that output isn't lost.

Non-goals: running destructors on `process::exit` or after a panic.

## Plan

The settled plan was to call `os::thread_local::destroy_all()` in `std::rt::leave_main`. That doesn't work as `leave_main` stands:

- It is a safe public function that returns, so any code can call it early. In `KEY.with(|value| thread::scope(|s| { s.spawn(|| read(value)); std::rt::leave_main(0); }))`, it would drop `value` while the other thread reads it. That compiles and runs today, harmlessly, since nothing is dropped.
- The prover refuses the call for the same reason. `MayWindUp`, which [`destroy_all`](/rattle/library/os/specs/Local.antt) asks for, needs a thread with its whole share and every stage alive, and the thread can call no contract afterward. `leave_main` has neither, and `main`'s contract doesn't give them to it.

Code can't call `main`, so a step that only the compiler can add after it wouldn't have the first problem. It still needs a proof that the thread may wind up.

`leave_main` turns off buffering before it returns, so what a later destructor prints needs no other flush.

## Waiting

- Maintainer: where should the main thread's destructors run, now that `leave_main` is ruled out?
  - Nowhere, and drop this quest (Recommended) - destructors are best effort by contract, the main thread skipping them is documented, and this adds nothing to the trusted base
  - In a step after `main` that only the compiler can add - it matches Rust on Linux, but the claim about `main`, and perhaps MIR's machine and the backend's launch proof, has to cover it, which would change the trusted base

## Related

- [Harden library/heap VMA limits, std::net DNS parsing, bounds diagnostics, and O3 runtime](/quest/m4/heap-vma-and-runtime-hardening.md) - also hardens runtime thread handling
- [Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts](https://github.com/kixel-ai/rattle/pull/135) - sibling `m4` stdlib API hardening quest

## Hosts

- linux
- x86_64 - proves the library and compiler and runs the executable tests
