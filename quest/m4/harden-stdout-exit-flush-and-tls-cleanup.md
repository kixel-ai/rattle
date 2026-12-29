# [S] Harden stdout exit flushing, EBADF handling, and thread-local destructor cleanup

## Goal

Eliminate silent data loss and destructor traps on process exit, closed standard streams, and thread-local teardown: fix `Stream::stop_buffering`'s race and arbitrary 1000-yield abandonment so `leave_main` and `std::process::exit` reliably flush buffered stdout, stop `Stdout`/`Stderr`/`Stdin` from silently fabricating `Ok` on `EBADF`, guard descriptors 0/1/2 at startup, run main-thread TLS destructors in `leave_main`, transition `!needs_drop` TLS slots to `DESTROYED`, default `uses(Global)` in `access::thread_local!`, and replace raw `abort()` in `LocalKey::initialize` with diagnostic panics.

Non-goals: adding signal-handler stdout flushing, rewriting `std::io::BufWriter` buffering policy, or duplicating PR `#33`'s joined-thread slot reuse.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ replace heuristic yield/try-lock exit flushing, silent `EBADF` swallowing, and main-thread/`access::thread_local!` TLS traps with deterministic synchronized teardown and fail-loud errors (rejected: increasing `YIELDS_TO_A_WRITE` from 1000 instead of fixing the root race; continuing to fabricate `Ok(bytes.len())` on `EBADF`; relying on prose warnings to remember `#[uses(Global)]` in `access::thread_local!`).

- **Synchronized exit flush & honest `EBADF` handling ([`rattle/library/std/src/io/shared_stream.rt`](/rattle/library/std/src/io/shared_stream.rt#L133-L150), [`shared_stream.rt`](/rattle/library/std/src/io/shared_stream.rt#L221-L298), [`io/input.rt`](/rattle/library/std/src/io/input.rt#L228-L238), [`std/src/process.rt`](/rattle/library/std/src/process.rt#L15-L20), [`std/src/rt.rt`](/rattle/library/std/src/rt.rt#L21-L49), [`std/src/os/fd.rt`](/rattle/library/std/src/os/fd.rt#L155-L169)):**
  - Today `Stream::stop_buffering()` (`shared_stream.rt:133-150`) races with `keep()` (`:221-235`) before `PENDING` is stored, abandons flushing after 1000 yields (`YIELDS_TO_A_WRITE`), bypasses `state.holds`, and discards flush errors. Replace the lock-free heuristic with a mutex-synchronized shutdown flag checked under `self.state.lock()` inside `keep`/`write_all` (with a bounded-panic/best-effort path only for `end_in_panic`) and expose explicit fallible flush before exit.
  - Stop fabricating `Ok(bytes.len())` on `Errno(BAD_DESCRIPTOR)` in `shared_stream.rt:288-298` and `Ok(0)` on `BAD_DESCRIPTOR` in `input.rt:228-238` so writes/reads to closed stdout/stderr/stdin surface real `EBADF` errors instead of silently succeeding.
  - Guard standard descriptors 0, 1, and 2 at runtime startup (checking whether they are open / reserving closed slots with `/dev/null` or failing closed) so `File::open` cannot accidentally claim fd 1 or 2 and have `println!` or panic messages overwrite an unrelated file.
- **Main-thread TLS teardown, `DESTROYED` state consistency, & `access::thread_local!` `uses(Global)` default ([`rattle/library/os/src/thread_local.rt`](/rattle/library/os/src/thread_local.rt#L14-L18), [`thread_local.rt`](/rattle/library/os/src/thread_local.rt#L79-L115), [`rattle/library/access/src/lib.rt`](/rattle/library/access/src/lib.rt#L35-L50), [`rattle/library/std/src/thread/local_key.rt`](/rattle/library/std/src/thread/local_key.rt#L36-L52), [`local_key.rt`](/rattle/library/std/src/thread/local_key.rt#L159-L200), [`rattle/library/std/src/rt.rt`](/rattle/library/std/src/rt.rt#L21-L28)):**
  - Call `os::thread_local::destroy_all()` in `std::rt::leave_main` before `OUTPUT.stop_buffering()` (matching spawned threads in `std/src/thread.rt:336, 499, 507`) so main-thread TLS destructors run deterministically on clean return from `main`.
  - Always transition `(*slot).state = DESTROYED` in `os::thread_local::destroy` (`thread_local.rt:113-115`) regardless of `mem::needs_drop::<T>()`, making `try_with` after destruction consistently return `Err(AccessError)` for both `Copy` and `Drop` TLS types.
  - Default `access::thread_local!` (`access/src/lib.rt:35-50`) to inject `uses [Global]` (matching `std::thread_local!` at `local_key.rt:36-52`), adding an explicit opt-out syntax only for allocator-internal TLS so heap-backed TLS values never destroy after `heap::ENDING`.
  - Replace raw `core::process::abort()` in `LocalKey::initialize` (`local_key.rt:159-167`) and silent value drop on `LENT` in `LocalKey::set` (`local_key.rt:192-200`) with clear `panicking::abort("...")` diagnostics.
- **Verification & bootstrap:**
  - Add executable and proof tests covering: concurrent stdout writing during `main` return / `exit`, closed-fd `stdout().write_all(...)` returning `Err(EBADF)`, startup with closed fd 1 not directing `println!` into a newly opened file, main-thread `thread_local!` Drop execution, `try_with` returning `Err` after teardown for `Cell<u32>`, and `access::thread_local!` dropping `Vec` safely before `heap::ENDING`.
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules (rebuilding `rattle/build/rattle` if any runtime/compiler file changes).

## Related

- [Harden library/heap VMA limits, std::net DNS parsing, bounds diagnostics, and O3 runtime](/quest/m4/heap-vma-and-runtime-hardening.md) - open PR `#33` also hardens runtime thread handling
- [Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts](/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md) - sibling `m4` stdlib API hardening quest

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` and runs exit-flush/TLS/fd executable tests
