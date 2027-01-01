# [M] Bound std::sync locks by fallible_allocations

## Goal

A crate whose `specs/Allows.antt` allows only `fallible_allocations` can take and release `std::sync` locks (`RwLock`, `Mutex`, `KeyedMutex`, `Condvar`, leveled or not), and one that allows `no_more` can call those methods that never wait, such as `try_read`. Zero new axioms.

Non-goals: `no_more` for anything that can wait or wake, since a futex call is itself a `fallible_allocations` effect ([`Mode.antt`](/rattle/logic/descriptions/src/Mode.antt)); changing `sync::arc` or `sync::promise`; or the `clock_gettime` rows, which [the `calls_named` quest](/quest/m2/tighten-std-allows-calls-named.md) owns.

## Plan

Decided 2026-12-31 (orchestrator, `/quest-import` `#211`): ✅ one quest through `core`, `os` and `std` for all the locks, as they share the limit and the proofs (rejected: `RwLock` alone, which repeats the same work for each lock; folding into the `calls_named` quest, which allows no `.rt` edit; only editing `Allows.antt`, which can't be proved, as below).

- **The blocker is in `os`:** the wait and wake rows in `rattle/library/os/specs/{Locking,Lock/Rows,Semaphore/Rows,Semaphore/Whole}.antt` ask for [`MayAllocate`](/rattle/library/core/specs/Unsafe/Allocating.antt), which includes aborting when the heap overflows. `fallible_allocations` forbids that, so no caller under it can meet the premise. The proofs never use the abort. Ask for `IsAllowed fallible_allocations` instead, and follow through `os/proofs/{Lock,Semaphore}/`.
- **`core`:** add `may_sleep` and `may_wake` to [`Lemmas/Steps/Fallible.antt`](/rattle/library/core/specs/Lemmas/Steps/Fallible.antt), beside its page lemmas. Leave `MayAllocate` as it is, since real allocations use it.
- **`std` specs and proofs:** replace `only_allocations` with a `fallible_allocations` version of it in `rattle/library/third_party/lambda-rust/std/specs/Concurrency/Mutex.antt`, its `Lib.antt` export, the helper in `std/proofs/Concurrency/Allocating.antt`, and each `spec` that cites it in `mutex`, `rw_lock`, `keyed_mutex` and their guards. Keep no alias of the old name.
- **`std/specs/Allows.antt`:** keep `("sync", allocations)` for `Arc`. Add `fallible_allocations` rows for `sync::{rw_lock,mutex,keyed_mutex,futex}`, and for `barrier`, `once`, `once_lock` and `lazy_lock` if they prove with no more work. Give `no_more` to constructors, `into_inner`, `get_mut`, guard derefs and the `try_` methods. `Debug` and `Display` impls that build text through `fmt` still allocate, so they keep `allocations` in rows of their own.
- **Tests** in `rattle/tests/programs/allowing/`: each lock, leveled and not, under `fallible_allocations`; `try_read` and `try_lock` under `no_more`. Refused: `read` and `lock` under `no_more`, and `Vec::push` with a lock held under `fallible_allocations`.
- **Verification:** prove `//library/core`, `//library/os` and `//library/std`, then the gate tier.

## Required

- [Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts](/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md) - its open PR `#135` rewrites the same guards, specs and proofs

## Closes

- [#211](https://github.com/kixel-ai/rattle/issues/211)

## Related

- [Tighten std calls_named entries](/quest/m2/tighten-std-allows-calls-named.md) - other rows of the same table
- [Polish PR #32](/quest/m4/polish-pr32-condvar-allows-extend-and-headers.md) - narrows `Condvar` rows of the same table

## Hosts

- linux
- x86_64 - proves `library/core..std` and the compiler
