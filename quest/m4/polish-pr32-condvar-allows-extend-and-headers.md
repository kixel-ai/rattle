# [S] Polish PR #32 Condvar::wait_timeout_while, Allows.antt narrowing, extend totality, dead test, and headers

## Goal

Fix the five targeted stdlib/contract flaws identified in our 2026-12-29 audit of merged PR `#32`: narrow `Allows.antt` so pure `WaitTimeoutResult::timed_out` and `String::into_raw_parts` are `no_more`, eliminate 2 redundant `clock_gettime` syscalls per wakeup (and 1 on immediate-false entry) in `Condvar::wait_timeout_while`, restore `total_if` on the 6 partial inherent collection `extend` methods, replace dead `#[cfg(test)] fn swapped_neighbors` with an active proved caller test, and fix the 9 misattributed copyright headers contradicting `PORTS.md`.

Non-goals: reverting PR `#32`, reopening the settled inherent `extend` shadowing design, or adding `Leveled` timed condvar waits on `Listener` (track separately if pulled).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ clean up PR `#32`'s verified effect, syscall, totality, dead-test, and attribution flaws in a focused `[S]` `m4` quest (rejected: leaving pure `WaitTimeoutResult::timed_out` tainted with `clock_gettime` + heap aborts under `limited_to { no_more }`; deferring the fixes indefinitely).

- **Narrow `std/specs/Allows.antt` for `WaitTimeoutResult::timed_out` and `String::into_raw_parts` ([`rattle/library/std/specs/Allows.antt:719-775`](/rattle/library/std/specs/Allows.antt#L755-L775)):**
  - Replace the module-wide `("sync::mutex::condvar::timed", calls_named [ "clock_gettime" ])` at line 770 with `("sync::mutex::condvar::timed::impl-Condvar", calls_named [ "clock_gettime" ])` and `("sync::mutex::condvar::timed::impl-WaitTimeoutResult::timed_out", no_more)` (and `no_more` on private `MutexGuard::wait_at_most` if applicable), so callers under `limited_to { no_more }` / `fallible_allocations` / `allocations` can read `status.timed_out()`. Add a `limited_to { no_more }` test covering `WaitTimeoutResult::timed_out()`.
  - Add `("string::impl-String::into_raw_parts", no_more)` to `std/specs/Allows.antt` (matching `String::into_bytes` and `alloc/specs/Allows.antt`'s `vec::raw_parts`), and clarify doc comments on `Vec::into_raw_parts` and `String::into_raw_parts` explaining that they drop allocation ownership (directing proved round-trip callers to `Vec::into_parts` / `String::into_bytes().into_parts()`).
- **Eliminate redundant `clock_gettime` syscalls in `Condvar::wait_timeout_while` ([`rattle/library/std/src/sync/mutex/condvar/timed.rt:42-62`](/rattle/library/std/src/sync/mutex/condvar/timed.rt#L42-L62)):**
  - Today line 52 calls `Instant::now()` *before* checking `while condition(&mut *guard)` (wasting a syscall when already false), and line 59 delegates to `self.wait_timeout(guard, left)` and discards its `WaitTimeoutResult`, executing **3 `clock_gettime` syscalls per wakeup** plus a redundant `self.notices.load(Ordering::Acquire)`.
  - Lazily sample `let mut start: Option<Instant> = None;` only after `condition(&mut *guard)` first returns `true`, and call `guard.wait_at_most(&self.notices, seen, left)` directly inside the loop (cutting wakeups from 3 `clock_gettime` calls to 1, and immediate-false entry from 1 to 0).
- **Restore `total_if` on 6 partial inherent `extend` methods & fix `std/README.md`:**
  - Add `total_if` (propagating `I-Iterator.next-total_if` and element/key totality, matching `core::iter::extending::extend_each` and `binary_heap::extending::add_items`) to `BTreeMap::extend`, `BTreeSet::extend`, `HashMap::extend`, `HashSet::extend`, `BinaryHeap::extend`, and `VecDeque::extend` ([`rattle/library/std/src/collections/extending.rt`](/rattle/library/std/src/collections/extending.rt), [`binary_heap/extending.rt`](/rattle/library/std/src/collections/binary_heap/extending.rt), [`vec_deque/extending.rt`](/rattle/library/std/src/collections/vec_deque/extending.rt)), so `#![total]` crates can use `.extend(...)` uniformly (and add `#![total]` coverage in `rattle/library/std/tests/collections/extended/`). Note: rebase cleanly if PR `#34` (`seeded-build-hasher-and-fallible-collections`) has updated `HashMap::extend`/`HashSet::extend`'s `Hashes` arity.
  - Fix [`rattle/library/std/README.md:161`](/rattle/library/std/README.md#L161) to note that `String::extend` bounds `String: Extend<I::Item>` directly and does not shadow custom `Extend` impls on `String`.
- **Replace dead `#[cfg(test)] fn swapped_neighbors`, prune dead `Parse.antt` lemmas, & fix copyright headers:**
  - Replace dead `#[cfg(test)] fn swapped_neighbors` at [`rattle/library/alloc/src/vec/gap.rt:375-384`](/rattle/library/alloc/src/vec/gap.rt#L375-L384) (never compiled/proved because `//library/alloc` omits `cfg(test)`) with an active proved caller test (coordinating cleanly with PR `#117` `expose-std-vec-gap.md`).
  - Prune the 4 unused `pub` lemmas in [`rattle/library/core/proofs/Values/Parse.antt:76-114`](/rattle/library/core/proofs/Values/Parse.antt#L76-L114) (`natural_is_integer`, `minus_is_integer`, `one_natural_kind`, `one_integer_kind`).
  - Align file copyright headers with [`rattle/library/PORTS.md`](/rattle/library/PORTS.md): fix `Copyright 2026 Anthropic PBC` on new PR `#32` files (`rattle/library/std/tests/stated_views/{BUILD.bazel,proofs/Lib.antt,src/lib.rt}`), fix `Open Rattle contributors` -> `rattle-foundation/rattle` attribution on `alloc/src/vec/raw_parts.rt:3`, `std/src/string.rt:3`, `core/src/result.rt:2`, `core/proofs/Values/Result.antt:2`, `std/proofs/Utf16.antt:1`, `tests/library/operators/result_drops.rt:1`, and add missing `Copyright` lines beside `SPDX-License-Identifier: Apache-2.0` on `core/proofs/Numbers/Integers/Ones.antt:1`, `core/proofs/Sequences/Slice/Places.antt:1`, `tests/library/bits/proofs/Lib.antt:1`.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (since `library/{core,alloc,std}` `.rt` files are hashed by `hash_compiler`, confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` plus `bazel test //tests/library/threads/timed_waits:all` with zero new axioms.

## Related

- [Expose std::vec::Gap with safe zero-allocation editing API](/quest/m4/expose-std-vec-gap.md) - open PR `#117` also exercises `Gap::neighbors_mut`
- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - open PR `#34` updates `HashMap`/`HashSet` `Hashes` arity used in `collections/extending.rt`
- [Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts](/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md) - sibling `m4` `MutexGuard`/`Condvar` quest

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
