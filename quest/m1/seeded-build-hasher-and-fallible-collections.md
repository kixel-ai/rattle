# [M] Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs

## Goal

Fix Rattle's `BuildHasher` contract so seeded hashers (`RandomState` and a new `SeededFoldState`) carry nontrivial deterministic-per-seed specifications instead of trivial `⊤` while preserving `FoldState` as the fixed-seed default for total `HashMap::new()` callers, add `Hasher` specs to `DefaultHasher` (`SipHash`), and finish the remaining fallible allocation (`try_*`) and custom-allocator (`A: Allocator = Global`) gaps across `core`, `alloc`, and `std` collections left after PR `#5`.

Non-goals: changing `HashMap::new()`'s default fixed-seed `FoldState` (which total callers in the library and compiler rely on without `getrandom`), changing `RawMap`'s two-allocation memory layout (owned by [`/quest/m4/hashmap-single-alloc.md`](/quest/m4/hashmap-single-alloc.md)), or adding unproved Rust-dialect `LooseMap` shims.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ fix seeded `BuildHasher` soundness/DoS-resistance and finish fallible/allocator stdlib APIs in `m1` so network-facing servers (`moq`, `kuic`, `klaw`) have proved OOM-safe, hash-flood-resistant collections.

- **Seeded `BuildHasher` & `DefaultHasher` specs ([`rattle/library/core/src/hash/build.rt`](/rattle/library/core/src/hash/build.rt), [`fold.rt`](/rattle/library/core/src/hash/fold.rt), [`sip.rt`](/rattle/library/core/src/hash/sip.rt), [`rattle/library/std/src/collections/hash_map/random_state.rt`](/rattle/library/std/src/collections/hash_map/random_state.rt)):**
  - Extend `BuildHasher::ghost starts` in [`core/src/hash/build.rt:13`](/rattle/library/core/src/hash/build.rt#L13) to take `Self` (the builder's value/seed) so each `BuildHasher` instance specifies the exact initial state of `build_hasher(&self)`.
  - Keep the existing unit struct `FoldState` unchanged as the fixed-seed default used by `HashMap::new()` ([`rattle/library/std/src/collections/hash_map/map.rt:68`](/rattle/library/std/src/collections/hash_map/map.rt#L68)) so total callers in the library and compiler keep proving without `getrandom` and existing `with_hasher(FoldState)` calls keep compiling.
  - Add a new seeded builder type `SeededFoldState` (e.g. `SeededFoldState::new(seed)`) for deterministic caller-seeded hashing, and replace `RandomState`'s trivial `starts = λ _ _. ⊤` with a nontrivial per-instance seed specification while keeping `RandomState::new()`'s `getrandom` seeding cleanly specified.
  - Add proved `Hasher` contracts to `DefaultHasher` in `core/src/hash/sip.rt` (matching `FoldHasher`'s contract shape).
- **Remaining fallible allocation & `A: Allocator = Global` collection APIs (`rattle/library/alloc/`, `rattle/library/std/`):**
  - Add proved fallible methods missing after PR `#5`: `HashSet::try_insert`, `HashSet::try_with_capacity`, `HashMap::try_reserve` / `HashMap::try_entry` (or fallible entry insertion), `String::try_with_capacity` / `String::try_from_utf8` (note `String::try_push_str` already exists at `rattle/library/std/src/string/editing.rt:52`), and `Box::try_new_zeroed` / `Box::try_new_zeroed_in` ([`rattle/library/alloc/src/boxed.rt`](/rattle/library/alloc/src/boxed.rt)).
  - Thread `A: Allocator = Global` through `String` ([`rattle/library/std/src/string.rt`](/rattle/library/std/src/string.rt)), `HashMap` ([`rattle/library/std/src/collections/hash_map.rt`](/rattle/library/std/src/collections/hash_map.rt)), `HashSet` ([`rattle/library/std/src/collections/hash_set.rt`](/rattle/library/std/src/collections/hash_set.rt)), `BTreeMap`, and `BTreeSet` (matching `Vec<T, A>` and `Box<T, A>`) with `*_in` constructors so arena/bump allocators work across all core collections.
- **Documentation, verification & bootstrap:**
  - Update [`rattle/docs/REFERENCE.md:521`](/rattle/docs/REFERENCE.md#L521) (which currently states `String` and the maps take no allocator) and `rattle/library/std/README.md` to document `SeededFoldState`, `RandomState`, `DefaultHasher` specs, and allocator-parameterized collections.
  - Check every downstream caller in `rattle/compiler/` and `rattle/library/` for compatibility with the updated `BuildHasher::ghost starts` signature and `A: Allocator = Global` defaults (existing unparameterized `String` / `HashMap<K, V>` call sites must remain source-compatible).
  - Add proof and unit tests verifying `SeededFoldState`/`RandomState`/`DefaultHasher` contracts, fallible OOM error returns without panics, and custom-allocator `HashMap`/`String` usage.
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules (rebuilding `rattle/build/rattle` via `./bootstrap.sh build/rattle` if any compiler or logic file changes).

## Related

- [Optimize RawMap (HashMap) to a single heap allocation](/quest/m4/hashmap-single-alloc.md) - downstream `m4` layout optimization that requires this quest's `Allocator` and `try_*` APIs
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - complementary `m4` stdlib contract strengthenings

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
