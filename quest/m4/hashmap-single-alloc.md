# [M] Optimize RawMap (HashMap) to a single heap allocation

## Goal

Merge `RawMap<K, V>`'s separate `HashTable` (`Block`) and `Slots<(K, V)>` heap allocations ([`rattle/library/std/src/collections/hash_map.rt:45-47`](/rattle/library/std/src/collections/hash_map.rt#L45-L47)) into a single aligned heap allocation—halving allocator round-trips on create/grow/drop and cutting lookup cache misses across `moq`, `klaw`, and `rattle2`—with full zero-axiom AnTT ownership and layout proofs.

Non-goals: altering public `HashMap`/`HashSet` API signatures or weakening their functional AnTT contracts, changing `write!`/`writeln!` formatting (already streaming without an intermediate `String` via [`rattle/library/std/src/fmt/pieces.rt`](/rattle/library/std/src/fmt/pieces.rt)), or adding unproved Rust-dialect `LooseMap` shims.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ optimize `RawMap`'s two-allocation layout in `m4` (independent of `m3`) after `m1`'s `Allocator` and `try_*` `HashMap` APIs land, strictly preserving zero-axiom full stdlib proofs.

- **Single-allocation `RawMap<K, V>` ([`rattle/library/std/src/collections/hash_map.rt:45-47`](/rattle/library/std/src/collections/hash_map.rt#L45-L47), [`rattle/library/std/src/collections/hash_table.rt`](/rattle/library/std/src/collections/hash_table.rt)):**
  - Today `RawMap<K, V>` owns two separate heap buffers (`table: HashTable` holding a `Block` and `slots: Slots<(K, V)>`), requiring two allocator round-trips per grow/create and two independent cache-line fetches per probe.
  - Combine the control-tag/mark `Block` bytes and the aligned `(K, V)` slot array into a single allocation with explicit padding/alignment layout proofs in `rattle/library/std/specs/Collections/` (handling arbitrary `align_of::<(K, V)>()`, zero-sized keys/values, and the `A: Allocator` + fallible `try_*` APIs from [`/quest/m1/seeded-build-hasher-and-fallible-collections.md`](/quest/m1/seeded-build-hasher-and-fallible-collections.md) cleanly).
  - Verify all `HashMap` and `HashSet` contracts (`Entry`, `Iter`, `Drain`, `Drop`, `Clone`, `try_*`) remain intact or strengthened with zero new axioms.
- **Verification & benchmarks:**
  - Benchmark `HashMap` create/insert/lookup/drop allocation counts (confirming 1 allocation per grow instead of 2) and lookup throughput before vs after.
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Required

- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - adds `A: Allocator` and `try_*` APIs on `HashMap`/`HashSet` so both `hash_map.rt` rewrites do not collide

## Related

- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - sibling `m4` stdlib quest

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
