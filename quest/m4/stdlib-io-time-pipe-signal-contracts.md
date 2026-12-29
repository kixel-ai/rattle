# [M] Complete Instant::try_now, env::try_args, pipe, Signals::try_wait, and PollFn contracts

## Goal

Complete missing zero-axiom proved contracts on `Instant::try_now` / `Reading::try_monotonic`, `env::try_args`, `std::io::pipe` (`PipeReader`/`PipeWriter`), and `core::future::PollFn`, and switch `Signals` to `SFD_NONBLOCK` to provide a race-free proved non-blocking `Signals::try_wait`.

Non-goals: adding a separate `Signals::new_nonblocking` or `NonBlockingSignals` type, introducing a TOCTOU-racy `poll(0)` + blocking `read` implementation for `Signals::try_wait`, duplicating `Pending::poll` (already handled in PR `#32`), or adding `io` clauses directly onto `Read`/`Write` trait methods (trait methods cannot carry `io` clauses per `conflicts.rt`).

## Plan

Decided 2026-12-28 (maintainer, `/quest-import` `#94`): ✅ own `## Closes` for `https://github.com/kixel-ai/rattle/issues/94` in this `m4` quest (so `#94` closes only when `m4` stdlib work completes, not prematurely on the `m2` CLI quest) and fold `core::future::PollFn`'s `ghost reaches` from `#93` here (dropping `Pending`, already handled in PR `#32`).
Decided 2026-12-28 (maintainer, `/quest-import` `#94`): ✅ open `signalfd4` with `SFD_CLOEXEC | SFD_NONBLOCK` (`0x8_0800`) in `Signals::new` (updating [`rattle/library/std/specs/System/Signals.antt`](/rattle/library/std/specs/System/Signals.antt#L34-L35)), implementing `try_wait` via direct non-blocking `read` (`EAGAIN` -> `Ok(None)`) and blocking `wait` via `poll` + non-blocking `read` so `Signals` remains a single `Sync` type with race-free `try_wait` (rejected: adding a separate `Signals::new_nonblocking` or `NonBlockingSignals` type; rejected: naive `poll(0)` + blocking `read` which has a multi-threaded TOCTOU race).

- **`Instant::try_now` and `Reading::try_monotonic` IO contracts:**
  - [`rattle/library/std/src/time/instant.rt`](/rattle/library/std/src/time/instant.rt#L25-L31) and [`rattle/library/std/src/time/clock.rt`](/rattle/library/std/src/time/clock.rt#L88-L95) omit `always io` and `ensures io`.
  - Mirror `Reading::try_realtime` ([`clock.rt`](/rattle/library/std/src/time/clock.rt#L97-L107)) and `SystemTime::try_elapsed` ([`rattle/library/std/src/time/system.rt`](/rattle/library/std/src/time/system.rt#L50-L62)) using `specs.time.Asks` ([`rattle/library/std/specs/System/Time.antt`](/rattle/library/std/specs/System/Time.antt#L67-L69)) for monotonic clock queries.
- **`env::try_args` postcondition:**
  - [`rattle/library/std/src/env.rt`](/rattle/library/std/src/env.rt#L50-L57) omits `ensures`; add a postcondition matching `env::args` ([`env.rt`](/rattle/library/std/src/env.rt#L40-L48)) for `Ok(args)`.
- **`std::io::pipe` (`PipeReader` / `PipeWriter`) IO contracts, `Model`, and `close(self)`:**
  - [`rattle/library/std/src/io/pipe.rt`](/rattle/library/std/src/io/pipe.rt#L19-L34) lacks `io` clauses, `Model`, and `close(self)`, whereas `os::linux::pipe2` ([`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt#L1913-L1927)) already proves full `always io` / `ensures io`.
  - Because trait methods (`Read`/`Write`) cannot carry `io` clauses ([`rattle/compiler/proving/statements/src/functions/conflicts.rt`](/rattle/compiler/proving/statements/src/functions/conflicts.rt#L110-L113)), add `always io` / `ensures io` to `pipe()`, plus `Model` and `close(self)` on `PipeReader` and `PipeWriter` (matching `Signals`), and coordinate with [`typed-fd-apis-and-linear-logged-files.md`](/quest/m4/typed-fd-apis-and-linear-logged-files.md) (which moves `std::io::{read, write}` to `BorrowedFd<'_>`, usable directly via `as_fd()`).
- **Race-free non-blocking `Signals::try_wait` via `SFD_NONBLOCK`:**
  - In [`rattle/library/std/src/signal.rt`](/rattle/library/std/src/signal.rt#L18-L20) & [`#L77-L143`](/rattle/library/std/src/signal.rt#L77-L143), update `Signals::new` to pass `SFD_CLOEXEC | SFD_NONBLOCK` (`0x8_0800`) to `linux::signalfd4` ([`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt#L2267); [`rattle/logic/linux/signatures/src/Signatures.antt`](/rattle/logic/linux/signatures/src/Signatures.antt#L137) already permits `SFD_NONBLOCK` = `0x800` in `signalfd4`), and update `opening` in [`rattle/library/std/specs/System/Signals.antt`](/rattle/library/std/specs/System/Signals.antt#L34-L35) accordingly.
  - Implement `Signals::try_wait(&self) -> io::Result<Option<Signal>>` via direct non-blocking `read` (`EAGAIN` -> `Ok(None)`), and update `Signals::wait` to `linux::poll` ([`linux.rt`](/rattle/library/std/src/os/linux.rt#L5499); see also `fcntl_getfl` at [`linux.rt`](/rattle/library/std/src/os/linux.rt#L3953)) + non-blocking `read`, looping on spurious or raced `EAGAIN` and `EINTR`.
- **Strengthen `core::future::PollFn`'s `ghost reaches`:**
  - [`rattle/library/core/src/future/sources.rt`](/rattle/library/core/src/future/sources.rt#L65-L73) (symlink to [`rattle/library/third_party/rust/core/src/future/sources.rt`](/rattle/library/third_party/rust/core/src/future/sources.rt#L65-L73)) omits `ghost reaches`, inheriting trivial `Unit {m}` from [`rattle/library/core/src/future.rt`](/rattle/library/core/src/future.rt#L19).
  - Strengthen `PollFn`'s `ghost reaches` to expose `F-FnMut` so callers can prove outputs of `poll_fn` futures. (Note: `Pending` is already handled by PR `#32`.)
- **Verification & bootstrap:**
  - Add proved tests covering `Instant::try_now` IO logging, `env::try_args` postcondition, `std::io::pipe` creation + `close(self)`, `Signals::try_wait` (`Ok(None)` when empty and `Ok(Some(...))` when queued) + `Signals::wait`, and `PollFn` `reaches` propagation.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- https://github.com/kixel-ai/rattle/issues/94

## Related

- https://github.com/kixel-ai/rattle/issues/93 - folded `core::future::PollFn` `ghost reaches` from `#93` here
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - PR `#32` handles `Pending::poll`
- [Replace raw-u32 fd APIs with BorrowedFd, type os::linux buffers, and separate LoggedFile](/quest/m4/typed-fd-apis-and-linear-logged-files.md) - moves `std::io::{read, write}` to `BorrowedFd<'_>` usable directly on `PipeReader`/`PipeWriter` via `as_fd()`
- [Complete stdlib slot, slice, Vec::try_with_capacity, arena::local::Bump, and Zeroable ergonomics](/quest/m4/stdlib-slot-slice-vec-and-arena-ergonomics.md) - sibling `m4` stdlib quest from `#94`
- [Expose rattle interpret --unreliable and opt-in Bazel --notes forwarding](/quest/m2/cli-interpret-unreliable-and-bazel-notes.md) - sibling `m2` CLI/Bazel quest from `#94`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
