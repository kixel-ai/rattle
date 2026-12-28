# [L] Give strings, maps and sets an allocator parameter

## Goal

Let `String`, `HashMap`, `HashSet`, `BTreeMap` and `BTreeSet` take an allocator, with `*_in` constructors, as `Vec<T, A>` and `Box<T, A>` do, so arena and bump allocators work across all core collections. Unparameterized callers stay source-compatible, `String` stays `Any` in proofs, and the default maps grow by no word.

Non-goals: building the maps on `Vec<_, A>` (that would grow a `HashMap` from 4 words to about 9, and add allocations to each B-tree node), changing the hash map's two-allocation layout (owned by [`/quest/m4/hashmap-single-alloc.md`](/quest/m4/hashmap-single-alloc.md)), or adding unproved Rust-dialect shims.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ fix seeded `BuildHasher` soundness/DoS-resistance and finish fallible/allocator stdlib APIs in `m1` so network-facing servers (`moq`, `kuic`, `klaw`) have proved OOM-safe, hash-flood-resistant collections.

[PR #34](https://github.com/kixel-ai/rattle/pull/34) landed the seeded hashers and the `try_*` methods. The allocator parameters are what remains: the maps and sets keep their data in blocks that are fixed to the global heap, with separation-logic proofs by hand, and `String<A>` needs a change to the logic first.

- **`String<A>`, after the logic's `Any` covers a type at its default arguments:**
  - Today a proof has `T: Any` only for a scalar other than `char`, `&'static str`, and a type with no parameters. Two equal `TypeId`s show only that the MIR types are the same, so `plain_name` in [`rattle/logic/descriptions/src/Generics/Any.antt`](/rattle/logic/descriptions/src/Generics/Any.antt) has to give the one name for each. `String<Global>`'s name holds `Global`'s `Allocator` evidence, which its MIR type doesn't. So `downcast_ref::<String>()` would lose its contract, and with it `std::panic::panic_any`, `std::rt::panic` and the example [`dyns/texts`](/rattle/compiler/proving/proof-terms/tests/examples/dyns/texts).
  - That changes the logic, its lemmas and the proofs by hand in [`rattle/library/core/proofs/Unsafe/Any.antt`](/rattle/library/core/proofs/Unsafe/Any.antt), so it needs a new bootstrap. Split it into its own quest if it turns out large.
  - A draft of `String<A>` whose string proofs pass a trial is in PR #34's history, at `cb3145604`. It states a type's first value at its defaults (`rattle/compiler/proving/goals/src/shapes.rt`), since `String::new()` in a `static` is owned only for a known allocator. An index there still has an overflow goal to prove. Its `deref`, comparisons, `capacity` and `make_ascii_*` still need `limited_to (λ _ _. no_effects)`, as the getters have, or callers that ban the heap's abort lose their proofs.
- **Allocator-generic blocks:**
  - `Headed` and the table's `Block` ([`rattle/library/std/src/collections/hash_table/`](/rattle/library/std/src/collections/hash_table)), `Slots` ([`rattle/library/alloc/src/vec/block.rt`](/rattle/library/alloc/src/vec/block.rt)), and the B-tree's `Block` ([`rattle/library/std/src/collections/btree_map/block.rt`](/rattle/library/std/src/collections/btree_map/block.rt)).
  - A generic allocator lends its blocks, so the proofs by hand change their ownership predicate from the heap's to `A`'s. `Vec<T, A>`'s are the model ([`rattle/library/alloc/proofs/Vec/`](/rattle/library/alloc/proofs/Vec)). The hash table's are in [`Headed.antt`](/rattle/library/std/proofs/Collections/HashTable/Headed.antt) and [`HeadedLaws.antt`](/rattle/library/std/proofs/Collections/HashTable/HeadedLaws.antt).
- **Then the maps and sets:** thread `A` through the four types, their entries and their iterators, with `new_in`, `with_capacity_in` and `try_with_capacity_in` where the global form exists. A method that makes a second buffer needs `A: Copy`, as `Vec`'s do.
  - The type's facts, such as a length's bound, hold only for a concrete allocator. Generic code has to check its additions.
- **Docs and tests:** drop `String`, the maps and the sets from the list of types with no allocator in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md), and test each with a custom allocator, including one that runs out.
- **Verification:** `size_of` of each default collection is unchanged. Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Optimize RawMap (HashMap) to a single heap allocation](/quest/m4/hashmap-single-alloc.md) - downstream `m4` layout optimization that requires this quest's `Allocator` parameter
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - complementary `m4` stdlib contract strengthenings

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
