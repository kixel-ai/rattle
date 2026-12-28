# [L] Give the hash and B-tree maps and sets an allocator parameter

## Goal

Let `HashMap`, `HashSet`, `BTreeMap` and `BTreeSet` take an allocator, with `*_in` constructors, as `Vec<T, A>`, `Box<T, A>` and `String<A>` do, so arena and bump allocators work across all core collections. Unparameterized callers stay source-compatible, and the default maps grow by no word.

Non-goals: building the maps on `Vec<_, A>` (that would grow a `HashMap` from 4 words to about 9, and add allocations to each B-tree node), changing the hash map's two-allocation layout (owned by [`/quest/m4/hashmap-single-alloc.md`](/quest/m4/hashmap-single-alloc.md)), or adding unproved Rust-dialect shims.

## Plan

Decided 2026-12-27 (coordinator, [PR #34](https://github.com/kixel-ai/rattle/pull/34)): ✅ split from `m1`'s seeded-hasher quest, since these collections keep their data in blocks that are fixed to the global heap, with separation-logic proofs by hand.

- **Allocator-generic blocks, first:**
  - `Headed` and the table's `Block` ([`rattle/library/std/src/collections/hash_table/`](/rattle/library/std/src/collections/hash_table)), `Slots` ([`rattle/library/alloc/src/vec/block.rt`](/rattle/library/alloc/src/vec/block.rt)), and the B-tree's `Block` ([`rattle/library/std/src/collections/btree_map/block.rt`](/rattle/library/std/src/collections/btree_map/block.rt)).
  - A generic allocator lends its blocks, so the proofs by hand change their ownership predicate from the heap's to `A`'s. `Vec<T, A>`'s are the model ([`rattle/library/alloc/proofs/Vec/`](/rattle/library/alloc/proofs/Vec)). The hash table's are in [`Headed.antt`](/rattle/library/std/proofs/Collections/HashTable/Headed.antt) and [`HeadedLaws.antt`](/rattle/library/std/proofs/Collections/HashTable/HeadedLaws.antt).
- **Then the collections:** thread `A` through the four types, their entries and their iterators, with `new_in`, `with_capacity_in` and `try_with_capacity_in` where the global form exists. A method that makes a second buffer needs `A: Copy`, as `Vec`'s and `String`'s do.
  - The type's facts, such as a length's bound, hold only for a concrete allocator. Generic code has to check its additions.
- **Docs and tests:** drop the maps and sets from the list of types with no allocator in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md), and test each with a custom allocator, including one that runs out.
- **Verification:** `size_of` of each default collection is unchanged. Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Optimize RawMap (HashMap) to a single heap allocation](/quest/m4/hashmap-single-alloc.md) - builds on this quest's generic blocks

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
