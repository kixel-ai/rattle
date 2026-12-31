# [M] Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts

## Goal

Eliminate lock-debt abandonment on leveled mutexes, fix `Barrier` round wraparound, and close `std::fmt` contract vacuity and buffering traps: split a linear `LeveledMutexGuard` (no `Drop`, only `unlock(self)`) from `MutexGuard`, require `Passes` unconditionally in `Display`/`Debug` traits (eliminating bogus `Err(fmt::Error)` impls and hidden panic branches in `format!`/`to_string`/`io::Error::new`), remove the empty-write skip in `Formatter::write_any`, and stream `Display::fmt` directly into generic writers without unbounded heap `String` gathering.

Non-goals: replacing `Mutex<T, Unleveled>` as the default `Mutex<T>` (since leveled locks forbid IO while held), rejecting `Barrier::new(0)` (which [`rattle/tests/library/threads/locks.rt:45`](/rattle/tests/library/threads/locks.rt#L45) preserves for Rust compatibility), or duplicating PR `#32`'s `Condvar::wait_timeout`.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ split linear `LeveledMutexGuard` from `MutexGuard` using Rattle's linear types and make `Display`/`Debug` `Passes` unconditional with direct streaming rather than `String`-gathering `fmt_to` (rejected: making `Mutex<T>` leveled by default, which breaks every IO-holding mutex; keeping `Drop` on `LeveledMutexGuard` with prose warnings about `drop(guard)`; leaving `Barrier::new(0)` rejected when tests explicitly expect Rust's `Barrier::new(0)` semantics).

- **Linear `LeveledMutexGuard` & `Barrier` wraparound fix ([`rattle/library/std/src/sync/mutex.rt`](/rattle/library/std/src/sync/mutex.rt#L180-L235), [`rattle/library/os/specs/Locking.antt`](/rattle/library/os/specs/Locking.antt#L92-L125), [`rattle/library/std/src/sync/barrier.rt`](/rattle/library/std/src/sync/barrier.rt#L25-L46)):**
  - Today `Mutex<T, Leveled>::lock()` returns the same `MutexGuard<'a, T>` as `Unleveled` locks, whose `impl Drop` silently falls back to `abandons` when reached through a generic bound (`drop(guard)`, `Option`, `Vec`), freeing the lock while leaving the thread's wake-up debt unpaid forever.
  - Split `LeveledMutexGuard<'a, T>` (and matching `LeveledRwLockReadGuard`/`LeveledRwLockWriteGuard` where leveled `RwLock` exists) as a **linear** type with NO `impl Drop` and an explicit `#[total] pub fn unlock(self)` paying the thread's debt (removing the `debt.is_owed ≡ false` noise from unleveled `MutexGuard` / `Condvar::wait` and making debt abandonment unrepresentable).
  - Fix `Barrier::wait` (`barrier.rt:25-46`) so round counting cannot corrupt when `ticket` wraps modulo `2^64` for `threads` not dividing `2^64` (tracking `(generation, arrived)` atomically or resetting per generation).
- **Non-vacuous `Display`/`Debug` contracts & direct streaming ([`rattle/library/std/src/fmt.rt`](/rattle/library/std/src/fmt.rt#L53-L101), [`rattle/library/std/src/fmt/formatter.rt`](/rattle/library/std/src/fmt/formatter.rt#L60), [`formatter.rt`](/rattle/library/std/src/fmt/formatter.rt#L255-L270), [`rattle/library/std/specs/Fmt.antt`](/rattle/library/std/specs/Fmt.antt#L82-L120), [`rattle/library/std/src/string.rt`](/rattle/library/std/src/string.rt#L677-L686), [`std/src/io/error.rt`](/rattle/library/std/src/io/error.rt#L100-L118)):**
  - Today `Display`/`Debug` impls without `ghost shows` have `ensures { ⊤ }` and can legally return `Err(fmt::Error)` even into `String`, causing unexpected runtime panics (`fmt::impl_failed()`) in `ToString::to_string`, `format!`, `io::Write::write_fmt`, `Stdout::write_fmt`, and `io::Error::new`.
  - Require `Passes` (a formatter may return `Err` only when its underlying writer fails) unconditionally in `Display`, `Debug`, `Binary`, `Octal`, `LowerHex`, `UpperHex`, `LowerExp`, `UpperExp`, and `Pointer` trait contracts—even when `shows = None`—and preserve `Passes` across `fmt::Arguments` (`&dyn AnyArguments`) so `to_string`, `format!`, and `io::Error::new` eliminate `is_stated shows ≡ false` panic paths.
  - Stop `Formatter::write_any` (`formatter.rt:261-269`) from short-circuiting on `text.is_empty()` without invoking the writer (so failing writers cannot miss errors on empty formatted values).
  - Stream `Display::fmt` directly into the underlying writer (`Formatter<'a, W: Write>` or `&mut dyn fmt::Write`) instead of gathering the entire formatted value into a heap `String::with_capacity(128)` first (`fmt.rt:96-101`, `formatter.rt:250-260`), so bounded/fixed-buffer writers enforce output caps without heap OOM. (Because direct streaming writes incrementally as formatting proceeds, bytes written before a writer error remain in the writer—and with unconditional `Passes`, a `Display`/`Debug` impl can only fail once the writer itself has failed.)
- **Verification & bootstrap:**
  - Add negative proof tests confirming: `drop(leveled_guard)` is rejected at compile time (not `Drop`), a `Display` impl returning `Err(fmt::Error)` unconditionally fails verification even without `ghost shows`, a failing writer observes empty formatted writes, and a capped fixed-buffer `fmt::Write` stops formatting without unbounded heap growth.
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules (rebuilding `rattle/build/rattle` if any compiler/logic file changes).

## Related

- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](https://github.com/kixel-ai/rattle/pull/32) - merged PR `#32` added `Condvar::wait_timeout` on `MutexGuard`
- [Polish PR #32 Condvar::wait_timeout_while, Allows.antt narrowing, extend totality, dead test, and headers](/quest/m4/polish-pr32-condvar-allows-extend-and-headers.md) - sibling `m4` `Condvar` follow-up
- [Harden stdout exit flushing, EBADF handling, and thread-local destructor cleanup](/quest/m4/harden-stdout-exit-flush-and-tls-cleanup.md) - sibling `m4` stdlib runtime hardening quest

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
