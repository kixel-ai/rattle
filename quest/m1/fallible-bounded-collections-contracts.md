# [M] Expose remaining fallible bounded collection operations and Allows.antt contracts for VecDeque, BTreeMap, BTreeSet, and Box

## Goal

Close the remaining fallible-allocation and `Allows.antt` gaps blocking `moq-dev/kodecs#820` (`kodecs-srt` fallible allocation certification across `queue.rt`, `feedback.rt`, `send.rt`, `ring.rt`, `receive.rt`, and `lost.rt`): add proved `try_clone` to `std::collections::VecDeque`, `BTreeMap`, `BTreeSet`, and `Box` plus `Box::try_new(value)` (alongside existing `try_new_in`), and add missing `no_more` / `fallible_allocations` entries in `specs/Allows.antt` for non-allocating `VecDeque`/`BTreeMap`/`BTreeSet` accessors and removals so callers can prove `fallible_allocations` / `no_more` without broad `Allows.antt` exceptions and with zero new axioms.

Non-goals: re-implementing already-proved `std::collections::VecDeque::{try_with_capacity, try_push_back, try_push_front}` ([`rattle/library/std/src/collections/vec_deque/extending.rt:154-198`](/rattle/library/std/src/collections/vec_deque/extending.rt#L154-L198)) or adding a duplicate `BTreeSet::try_insert` alias beside existing `BTreeSet::try_put` ([`rattle/library/std/src/collections/btree_set.rt:190`](/rattle/library/std/src/collections/btree_set.rt#L190)), wrapping non-allocating `remove`/`pop` methods in fake `Result` return types, duplicating `HashSet`/`HashMap`/`String`/`Box::try_new_zeroed` work in [`/quest/m1/seeded-build-hasher-and-fallible-collections.md`](/quest/m1/seeded-build-hasher-and-fallible-collections.md) (open PR `#34`), or relaxing `V: Drop` for linear values in `BTreeMap` (owned by [`/quest/m1/btreemap-linear-values.md`](/quest/m1/btreemap-linear-values.md)).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#109`): ✅ plan `#109` as a narrow `m1` follow-up to PR `#5` / PR `#34` closing only what is actually missing on `main` (`try_clone` across `VecDeque`/`BTreeMap`/`BTreeSet`/`Box`, `Box::try_new`, and `Allows.antt` `no_more`/`fallible_allocations` entries for non-allocating accessors/removals), preserving existing `try_put` naming on `BTreeMap`/`BTreeSet` (rejected: expanding broad `Allows.antt` exceptions in `kodecs-srt`; wrapping non-allocating `remove`/`pop` in `Result`; adding a second public name `BTreeSet::try_insert` beside `BTreeSet::try_put`).

- **`std::collections::VecDeque<T>` missing `try_clone` and `Allows.antt` entries ([`rattle/library/std/src/collections/vec_deque.rt`](/rattle/library/std/src/collections/vec_deque.rt), [`rattle/library/std/specs/Allows.antt:169-186`](/rattle/library/std/specs/Allows.antt#L169-L186)):**
  - `try_reserve`, `try_reserve_exact`, `try_with_capacity`, `try_push_back`, `try_push_front` (`fallible_allocations`) and `new`, `len`, `is_empty`, `capacity`, `clear`, `pop_front`, `pop_back` (`no_more`) are already proved and budgeted in `Allows.antt:169-186`.
  - Add proved `VecDeque::try_clone(&self) -> Result<Self, AllocError>` (avoiding infallible `Clone::clone` heap aborts; `fallible_allocations` in `Allows.antt`).
  - Add `no_more` / `fallible_allocations` entries in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt) for the remaining non-allocating `VecDeque` methods currently inheriting `"collections" = allocations`: `front`, `front_mut`, `back`, `back_mut`, `get`, `get_mut`, `as_slices`, `as_mut_slices`, `remove`, `truncate`, `swap_remove_front`, `swap_remove_back`, `iter`, and `iter_mut`.
- **`BTreeMap` and `BTreeSet` missing `try_clone` and `Allows.antt` entries for removals/lookups ([`rattle/library/std/src/collections/btree_map.rt`](/rattle/library/std/src/collections/btree_map.rt), [`btree_set.rt`](/rattle/library/std/src/collections/btree_set.rt), [`rattle/library/std/specs/Allows.antt:34-87`](/rattle/library/std/specs/Allows.antt#L34-L87)):**
  - `BTreeMap::try_put` (`btree_map.rt:354`) and `BTreeSet::try_put` (`btree_set.rt:190`) already exist with OOM-rollback contracts and `fallible_allocations` in `Allows.antt:51,84`.
  - Add proved `BTreeMap::try_clone(&self) -> Result<Self, AllocError>` and `BTreeSet::try_clone(&self) -> Result<Self, AllocError>` (avoiding infallible `Clone::clone` heap aborts).
  - Add `no_more` / `fallible_allocations` entries in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt) for `BTreeMap::{remove, remove_entry, pop_first, pop_last, first_key_value, last_key_value, clear, iter, iter_mut, keys, values, values_mut}` and `BTreeSet::{remove, pop_first, pop_last, first, last, clear, iter}` (verifying that node removal, rebalancing, merge, and drop paths never abort on heap!).
- **`Box<T, A>` missing `try_new` and `try_clone` ([`rattle/library/alloc/src/boxed.rt:39-120`](/rattle/library/alloc/src/boxed.rt#L39-L120), [`rattle/library/alloc/specs/Allows.antt:24-32`](/rattle/library/alloc/specs/Allows.antt#L24-L32)):**
  - `Box::try_new_in(value, alloc)` already exists at [`boxed.rt:102`](/rattle/library/alloc/src/boxed.rt#L102) under `"boxed::impl-Box-T-A"` (`no_more`).
  - Add proved `Box::try_new(value: T) -> Result<Box<T>, T>` (forwarding to `Box::try_new_in(value, Global)`) and `Box::try_clone(&self) -> Result<Self, AllocError>` / `try_clone_in`, with `fallible_allocations` in [`rattle/library/alloc/specs/Allows.antt`](/rattle/library/alloc/specs/Allows.antt) (instead of inheriting `"boxed" = allocations`).
- **Coordinate with open PR `#34` (`seeded-build-hasher-and-fallible-collections.md`):**
  - PR `#34` threads `A: Allocator = Global` through `BTreeMap`/`BTreeSet` and adds `Box::try_new_zeroed`; rebase/coordinate cleanly so all new `try_*` methods support `A: Allocator` consistently.
- **Verification & bootstrap:**
  - Extend [`rattle/tests/programs/allowing/fallible_collections/src/main.rt`](/rattle/tests/programs/allowing/fallible_collections/src/main.rt) (or add sibling tests) under `limited_to { fallible_allocations }` and `limited_to { no_more }` exercising `VecDeque`/`BTreeMap`/`BTreeSet`/`Box` `try_clone`, `Box::try_new`, and all newly budgeted `remove`/`pop`/`front`/`back`/`get`/`truncate` operations (proving zero `heap_aborts`, zero lost values, and unchanged state on `Err`).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#109](https://github.com/kixel-ai/rattle/issues/109)

## Related

- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - open PR `#34` adds `A: Allocator` to `BTreeMap`/`BTreeSet` and `HashMap`/`HashSet`/`String`/`Box` fallible methods
- [Support linear values in BTreeMap insert, try_put, remove, remove_entry, pop_first, and pop_last](/quest/m1/btreemap-linear-values.md) - sibling `m1` `BTreeMap` quest (`#103`)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
