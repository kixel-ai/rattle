# [M] Parameterize HashMap, HashSet, BTreeMap, and BTreeSet by A: Allocator

## Goal

Give `HashMap`, `HashSet`, `BTreeMap`, and `BTreeSet` an `A: Allocator = Global` parameter with `new_in`, `with_capacity_in`, and `try_with_capacity_in` constructors (matching `Vec<T, A>` and `Box<T, A>`) by generalizing their backing blocks (`Headed`, hash-table `Block`, `Slots`, and B-tree `Block`) and hand-written separation-logic proofs to `A`, keeping unparameterized callers source-compatible and default map/set `size_of` unchanged, and unblocking [`/quest/m4/hashmap-single-alloc.md`](/quest/m4/hashmap-single-alloc.md).

Non-goals: building maps/sets on `Vec<_, A>` (which would grow `HashMap` from 4 words to ~9 and add per-node allocations to `BTreeMap`), extending `Any` or parameterizing `String<A>` (owned independently by [`/quest/m4/allocator-generic-string-and-default-any.md`](/quest/m4/allocator-generic-string-and-default-any.md)), merging `RawMap`'s two allocations into one (owned by [`/quest/m4/hashmap-single-alloc.md`](/quest/m4/hashmap-single-alloc.md)), or adding unproved Rust-dialect shims.

## Plan

Decided 2026-12-30 (maintainer, `/quest-plan` 24h audit): ✅ split PR `#34`'s remaining `[L]` rollover (`seeded-build-hasher-and-fallible-collections.md`) into this `[M]` `m4` quest (the prerequisite for `m4/hashmap-single-alloc.md`) and [`/quest/m4/allocator-generic-string-and-default-any.md`](/quest/m4/allocator-generic-string-and-default-any.md), keeping urgent `m1` unblocks free of multi-hundred-line hand-proof rewrites (rejected: keeping an unsplit `[L]` rollover in `m1`).

- **Generalize allocator-backed blocks & hand proofs:**
  - Parameterize `Headed` and hash-table `Block` ([`rattle/library/std/src/collections/hash_table/`](/rattle/library/std/src/collections/hash_table)), `Slots` ([`rattle/library/alloc/src/vec/block.rt`](/rattle/library/alloc/src/vec/block.rt)), and B-tree `Block` ([`rattle/library/std/src/collections/btree_map/block.rt`](/rattle/library/std/src/collections/btree_map/block.rt)) by `A: Allocator`.
  - Lift their hand-written separation-logic ownership predicates from the global heap to `A` (following `Vec<T, A>` in [`rattle/library/alloc/proofs/Vec/`](/rattle/library/alloc/proofs/Vec)), updating [`rattle/library/std/proofs/Collections/HashTable/Headed.antt`](/rattle/library/std/proofs/Collections/HashTable/Headed.antt) and [`HeadedLaws.antt`](/rattle/library/std/proofs/Collections/HashTable/HeadedLaws.antt) and the B-tree block proofs.
- **Thread `A: Allocator = Global` through maps, sets, entries, and iterators:**
  - Parameterize `HashMap<K, V, S = FoldState, A: Allocator = Global>`, `HashSet<T, S = FoldState, A: Allocator = Global>`, `BTreeMap<K, V, A: Allocator = Global>`, and `BTreeSet<T, A: Allocator = Global>`, plus their `Entry` and iterator types, adding `new_in`, `with_capacity_in`, `with_hasher_in`, `with_capacity_and_hasher_in`, and `try_with_capacity*_in` where the global forms exist (requiring `A: Copy` on methods that allocate a second buffer, matching `Vec<T, A>`).
  - Because length/capacity bounds tied to the global heap hold only for concrete `Global`, check additions explicitly in generic `A` code.
  - Drop maps and sets from the non-allocator-generic list in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
- **Tests, bootstrap & verification:**
  - Confirm `size_of` of each default map/set type is unchanged, and test all four collections with a custom/arena allocator including OOM exhaustion.
  - Rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test --tier gate` (`reference-check`, `rattle-proofs`: `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms or `unproved` modules.

## Related

- [Extend Any to default type arguments and add String<A: Allocator = Global>](/quest/m4/allocator-generic-string-and-default-any.md) - parallel `[M]` sibling split from PR `#34`'s rollover
- [Optimize RawMap (HashMap) to a single heap allocation](/quest/m4/hashmap-single-alloc.md) - downstream `m4` layout optimization requiring this quest's `Allocator` parameter
- [Make BTreeMap and BTreeSet removals OOM-abort-free without infallible refill allocations](/quest/m1/allocation-free-btree-removals.md) - sibling `BTreeMap` quest in `m1`
- [Support linear values in BTreeMap insert, try_put, remove, remove_entry, pop_first, and pop_last](/quest/m1/btreemap-linear-values.md) - sibling `BTreeMap` quest in `m1`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` (stages 4 == 5) and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
