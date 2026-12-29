# [M] Expose fallible bounded collection operations and contracts for VecDeque, BTreeMap, BTreeSet, and Box

## Goal

Close the fallible-allocation and allocation-free contract gaps blocking `moq-dev/kodecs#820` (`kodecs-srt` fallible allocation certification across `queue.rt`, `feedback.rt`, `send.rt`, `ring.rt`, `receive.rt`, and `lost.rt`): add proved `try_*` operations with rollback-on-OOM guarantees to `std::collections::VecDeque`, `BTreeMap`, `BTreeSet`, and `Box`, and narrow `specs/Allows.antt` on non-allocating `pop`/`remove` operations so callers can prove `fallible_allocations` / `no_more` without broad `Allows.antt` exceptions and with zero new axioms.

Non-goals: marking non-allocating `remove`/`pop` methods as returning `Result` (instead prove they never abort on heap via `Allows.antt` `no_more` and preserve state/ownership), duplicating `HashSet`/`HashMap`/`String`/`Box::try_new_zeroed` work already in [`/quest/m1/seeded-build-hasher-and-fallible-collections.md`](/quest/m1/seeded-build-hasher-and-fallible-collections.md) (open PR `#34`), or relaxing `V: Drop` for linear values in `BTreeMap` (owned by [`/quest/m1/btreemap-linear-values.md`](/quest/m1/btreemap-linear-values.md)).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#109`): ✅ plan `#109` as a focused `m1` follow-up to PR `#5` / PR `#34` extending proved `try_*` APIs and `Allows.antt` `no_more`/`fallible_allocations` coverage across `std::collections::VecDeque`, `BTreeMap`, `BTreeSet`, and `Box` with state-preserving OOM rollback contracts (rejected: expanding broad `Allows.antt` exceptions in `kodecs-srt`; wrapping non-allocating `remove`/`pop` in fake `Result` return types).

- **`std::collections::VecDeque<T>` fallible & allocation-free APIs ([`rattle/library/std/src/collections/vec_deque.rt`](/rattle/library/std/src/collections/vec_deque.rt), [`capacity.rt`](/rattle/library/std/src/collections/vec_deque/capacity.rt), [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt)):**
  - Today `std::collections::VecDeque` (ring buffer backed by `Slots<T>`) has `try_reserve`/`try_reserve_exact` ([`capacity.rt:32-47`](/rattle/library/std/src/collections/vec_deque/capacity.rt#L32-L47)) but lacks `try_with_capacity`, `try_push_back`, `try_push_front`, and `try_clone` (while `alloc::collections::VecDeque` already has `try_with_capacity`/`try_push_back`/`try_push_front`).
  - Add proved `try_with_capacity(capacity) -> Result<Self, AllocError>`, `try_push_back(&mut self, value: T) -> Result<(), T>` (returning `Err(value)` with `self.new ≡ self.old` on OOM), `try_push_front(&mut self, value: T) -> Result<(), T>`, and `try_clone(&self) -> Result<Self, AllocError>` (where `T: Clone + Drop` or `T: Copy`/`TryClone`), ensuring `Allows.antt` marks `try_*`, `pop_front`, `pop_back`, `remove`, `front`, `back`, `get`, `len`, `is_empty`, `clear`, and `truncate` as `no_more` / `fallible_allocations` (never `heap_aborts`).
- **`BTreeMap` and `BTreeSet` fallible operations & `Allows.antt` tightening ([`rattle/library/std/src/collections/btree_map.rt`](/rattle/library/std/src/collections/btree_map.rt#L353-L363), [`btree_set.rt`](/rattle/library/std/src/collections/btree_set.rt), [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt)):**
  - Audit `BTreeMap::try_put` ([`btree_map.rt:353-363`](/rattle/library/std/src/collections/btree_map.rt#L353-L363), already proved with rollback!) and expose matching `BTreeSet::try_insert(&mut self, value: K) -> Result<bool, K>` (returning `Err(value)` with `self.new ≡ self.old` on OOM, `Ok(true)` if inserted, `Ok(false)` if already present).
  - Add proved `BTreeMap::try_clone` and `BTreeSet::try_clone` (avoiding infallible `Clone::clone` heap aborts).
  - Audit `rattle/library/std/specs/Allows.antt` for `btree_map` and `btree_set` so `try_put`, `try_insert`, `try_clone`, `remove`, `remove_entry`, `pop_first`, `pop_last`, `get`, `get_mut`, `contains_key`, and `len` carry `fallible_allocations` or `no_more` (explicitly verifying that node removal/rebalancing/merge/drop paths never allocate or abort on heap!).
- **`Box<T, A>` fallible allocation & cloning ([`rattle/library/alloc/src/boxed.rt`](/rattle/library/alloc/src/boxed.rt#L95-L120), [`rattle/library/alloc/specs/Allows.antt`](/rattle/library/alloc/specs/Allows.antt)):**
  - Audit `Box::try_new` / `Box::try_new_in` (`boxed.rt`), add `Box::try_clone` if missing, and confirm `Allows.antt` allows `limited_to { fallible_allocations }` / `no_more` callers to construct and drop boxed values without `heap_aborts`.
- **Coordinate with open PR `#34` (`seeded-build-hasher-and-fallible-collections.md`):**
  - PR `#34` threads `A: Allocator = Global` through `BTreeMap`/`BTreeSet` and adds `Box::try_new_zeroed`; rebase/coordinate cleanly so all new `try_*` methods support `A: Allocator` consistently.
- **Verification & bootstrap:**
  - Add proved tests under `limited_to { fallible_allocations }` (and `limited_to { no_more }` for non-allocating `pop`/`remove`) exercising empty, replacement, duplicate-key, remove/pop, drop, and OOM rollback cases (proving zero `heap_aborts`, zero lost values, and unchanged state on `Err`) across `VecDeque`, `BTreeMap`, `BTreeSet`, and `Box`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#109](https://github.com/kixel-ai/rattle/issues/109)

## Related

- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - open PR `#34` adds `A: Allocator` to `BTreeMap`/`BTreeSet` and `HashMap`/`HashSet`/`String`/`Box` fallible methods
- [Support linear values in BTreeMap insert, try_put, remove, remove_entry, pop_first, and pop_last](/quest/m1/btreemap-linear-values.md) - sibling `m1` `BTreeMap` quest (`#103`)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
