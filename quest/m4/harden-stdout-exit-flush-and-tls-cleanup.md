# [S] Harden stdout exit flushing, EBADF handling, and thread-local destructor cleanup

## Goal

Eliminate silent data loss and destructor traps on process exit, closed standard streams, and thread-local teardown: fix `Stream::stop_buffering`'s `keep`/`PENDING` store race while keeping process exit bounded against stalled pipes, stop `Stdout`/`Stderr`/`Stdin` from silently fabricating `Ok` on `EBADF`, guard descriptors 0/1/2 at startup, run main-thread TLS destructors in `leave_main`, transition user `!needs_drop` TLS slots to `DESTROYED` without breaking printing from TLS destructors, default `uses [Global]` in `access::thread_local!` (exempting internal stream/allocator TLS flags), and replace raw `abort()` in `LocalKey::initialize` with diagnostic panics.

Non-goals: adding signal-handler stdout flushing, rewriting `std::io::BufWriter` buffering policy, or duplicating PR `#33`'s joined-thread slot reuse.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ close the `keep`/`PENDING` exit-flush race while keeping process exit bounded against stalled writers, surface real `EBADF` errors on closed standard streams, run main-thread TLS teardown, and default `uses [Global]` in `access::thread_local!` while exempting runtime stream/allocator TLS flags so printing from TLS destructors stays safe (rejected: blocking unconditionally on `self.state.lock()` at process exit, which hangs forever if a worker is stuck in `write(2)` on a full pipe; destroying `HOLDS_OUTPUT`/`HOLDS_ERROR` at user TLS stage; continuing to fabricate `Ok(bytes.len())` on `EBADF`).

- **Race-free bounded exit flush & honest `EBADF` handling ([`rattle/library/std/src/io/shared_stream.rt`](/rattle/library/std/src/io/shared_stream.rt#L18), [`shared_stream.rt`](/rattle/library/std/src/io/shared_stream.rt#L133-L150), [`shared_stream.rt`](/rattle/library/std/src/io/shared_stream.rt#L221-L298), [`io/input.rt`](/rattle/library/std/src/io/input.rt#L228-L238), [`std/src/process.rt`](/rattle/library/std/src/process.rt#L15-L20), [`std/src/rt.rt`](/rattle/library/std/src/rt.rt#L21-L49), [`std/src/os/fd.rt`](/rattle/library/std/src/os/fd.rt#L155-L169)):**
  - Today `Stream::stop_buffering()` (`shared_stream.rt:133-150`) can observe `EMPTY` while `keep()` (`:221-235`) holds `self.state` before storing `PENDING`, dropping a buffered line even when no write is stalled. Fix the `keep`/`PENDING` synchronization race (e.g., set `PENDING` or check `is_buffered` under `self.state` before buffering so a concurrent `stop_buffering` cannot see `EMPTY` and skip the pending line) while **preserving a bounded `try_lock`/yield budget** in `leave_main` and `std::process::exit` so a thread blocked in `write(2)` on a stalled pipe can never hang process exit forever (`shared_stream.rt:18`). Keep explicit `stdout().flush()` as the blocking fallible flush path.
  - Stop fabricating `Ok(bytes.len())` on `Errno(BAD_DESCRIPTOR)` in `shared_stream.rt:288-298` and `Ok(0)` on `BAD_DESCRIPTOR` in `input.rt:228-238` so writes/reads to closed stdout/stderr/stdin surface real `EBADF` errors instead of silently succeeding.
  - Guard standard descriptors 0, 1, and 2 at runtime startup (checking whether they are open / reserving closed slots with `/dev/null` or failing closed) so `File::open` cannot accidentally claim fd 1 or 2 and have `println!` or panic messages overwrite an unrelated file.
- **Main-thread TLS teardown, `DESTROYED` state consistency, & `access::thread_local!` `uses [Global]` default ([`rattle/library/os/src/thread_local.rt`](/rattle/library/os/src/thread_local.rt#L14-L18), [`thread_local.rt`](/rattle/library/os/src/thread_local.rt#L79-L115), [`rattle/library/access/src/lib.rt`](/rattle/library/access/src/lib.rt#L35-L50), [`rattle/library/std/src/thread/local_key.rt`](/rattle/library/std/src/thread/local_key.rt#L36-L52), [`local_key.rt`](/rattle/library/std/src/thread/local_key.rt#L159-L200), [`rattle/library/std/src/rt.rt`](/rattle/library/std/src/rt.rt#L21-L28)):**
  - Call `os::thread_local::destroy_all()` in `std::rt::leave_main` before `OUTPUT.stop_buffering()` (matching spawned threads in `std/src/thread.rt:336, 499, 507`) so main-thread TLS destructors run deterministically on clean return from `main`.
  - Default `access::thread_local!` (`access/src/lib.rt:35-50`) to inject `uses [Global]` (matching `std::thread_local!` at `local_key.rt:36-52`), adding an explicit opt-out syntax and **exempting internal runtime/stream flags** (`HOLDS_OUTPUT`, `HOLDS_ERROR`, and allocator-internal TLS) so those flags stay at the lowest stage and are destroyed last—never before user TLS destructors that call `println!`/`stdout().lock()`.
  - Transition user `!needs_drop` TLS slots to `DESTROYED` in `os::thread_local::destroy` (`thread_local.rt:113-115`) while keeping internal exempted stream-lock flags usable during user TLS teardown (or destroying them strictly after user stages), so `try_with` after teardown consistently returns `Err(AccessError)` for `Cell<u32>` without aborting prints from a TLS destructor.
  - Replace raw `core::process::abort()` in `LocalKey::initialize` (`local_key.rt:159-167`) and silent value drop on `LENT` in `LocalKey::set` (`local_key.rt:192-200`) with clear `panicking::abort("...")` diagnostics.
- **Verification & bootstrap:**
  - Add executable and proof tests covering: concurrent stdout writing during `main` return / `exit` (including verifying exit still completes when a worker is blocked on a full pipe), closed-fd `stdout().write_all(...)` returning `Err(EBADF)`, startup with closed fd 1 not directing `println!` into a newly opened file, main-thread `thread_local!` Drop execution, **printing to `stdout`/`stderr` from a user `thread_local!` `Drop` impl** on both main and spawned threads, `try_with` returning `Err` after teardown for `Cell<u32>`, and `access::thread_local!` dropping `Vec` safely before `heap::ENDING`.
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules (rebuilding `rattle/build/rattle` if any runtime/compiler file changes).

## Related

- [Harden library/heap VMA limits, std::net DNS parsing, bounds diagnostics, and O3 runtime](/quest/m4/heap-vma-and-runtime-hardening.md) - open PR `#33` also hardens runtime thread handling
- [Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts](/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md) - sibling `m4` stdlib API hardening quest

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` and runs exit-flush/TLS/fd executable tests
