# [M] Support linear values in BTreeMap insert, try_put, remove, remove_entry, pop_first, and pop_last

## Goal

Relax the `V: Drop` bound on `BTreeMap`'s ownership-returning mutations (`insert`, `try_put`, `remove`, `remove_entry`, `pop_first`, `pop_last`, alongside existing `BTreeMap::destroy_empty`) in [`rattle/library/std/src/collections/btree_map.rt`](/rattle/library/std/src/collections/btree_map.rt) and its internal `RawMap`/`Node` helpers so callers can store, look up, replace, extract, and drain linear values (such as open QUIC/MoQ stream `Half` obligations in `moq-dev/moq#14933`) directly in `BTreeMap<K, V>` without a two-lookup `Table<V>` workaround, with zero new axioms.

Non-goals: introducing a separate `LinearBTreeMap` type unless existing proofs cannot accommodate relaxed `V: Drop`, relaxing `V: Drop` on `clear`/`retain`/`Entry` APIs that can drop or abandon values, or changing `BTreeMap`'s `Model` representation or `Drop` impl (`K: Drop, V: Drop`).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ extend existing `std::collections::BTreeMap<K, V>` proof-first for linear values `V` across the ownership-returning API set (`insert`, `try_put`, `remove`, `remove_entry`, `pop_first`, `pop_last`, paired with existing `destroy_empty`), keeping `Entry` separate unless proven linear-safe, and landing in `m1` to unblock `moq-dev/moq#14933` (rejected: building a parallel `LinearBTreeMap` type up front; relaxing `V: Drop` globally onto `Entry`/dropping methods).

- **Audit and split `V: Drop` bounds inside `rattle/library/std/src/collections/btree_map/`:**
  - `BTreeMap::destroy_empty(self)` ([`btree_map.rt:115-119`](/rattle/library/std/src/collections/btree_map.rt#L115-L119)) and `Node::insert_at` ([`editing.rt:70`](/rattle/library/std/src/collections/btree_map/editing.rt#L70)) already require no `V: Drop` bound.
  - Move `insert`, `try_put`, `remove`, `remove_entry`, `pop_first`, and `pop_last` out of `impl<K: Ord + Drop, V: Drop> BTreeMap<K, V>` ([`btree_map.rt:329-424`](/rattle/library/std/src/collections/btree_map.rt#L329-L424)) into `impl<K: Ord + Drop, V> BTreeMap<K, V>` (preserving `K: Drop` for replaced/removed key drops in `insert`/`try_put`/`remove`, and considering `impl<K: Ord, V>` where neither `K` nor `V` is dropped, i.e., `remove_entry`/`pop_first`/`pop_last`).
  - Relax `V: Drop` in internal helpers where values are only moved and never dropped:
    - [`editing.rt:41-66`](/rattle/library/std/src/collections/btree_map/editing.rt#L41-L66) (`Node::remove_at` and its `mend`/`take_own` helpers), ensuring empty-node cleanup calls `destroy_empty` instead of implicit `Drop`.
    - [`fallible.rt:27-301`](/rattle/library/std/src/collections/btree_map/fallible.rt#L27-L301) (`RawMap::try_put_by`, `put_in_leaf`, `make_room`, `Node::{try_spread, try_unblock, try_grow, try_split_child, try_split}`, `try_blanks`, `exchange_tail`, `insert_for_last`) — replace dropping `truncate`/overwrite/pop paths on temporary empty `Node`s with linear-safe `destroy_empty()` / `Slots` moves so `V` needs no `Drop` bound even on OOM rollback.
    - [`raw.rt`](/rattle/library/std/src/collections/btree_map/raw.rt) and [`sorted.rt`](/rattle/library/std/src/collections/btree_map/sorted.rt) forwarding wrappers.
  - Keep `clear`, `retain`, `append`, `split_off`, `from_entries`, and `entry` under `V: Drop` (and confirm `Entry` cannot silently abandon linear values).
- **Proof obligations & tests:**
  - Preserve every existing `ensures` / `ensures drops` contract (including exact `K-Drop.dropped` on replaced keys in `insert`/`try_put` and removed keys in `remove`, and exact rollback with zero dropped values on `try_put` `Err((key, value))`).
  - Add proved tests in `rattle/library/std/tests/` using a non-`Drop` linear `Half` witness exercising: `new`, `insert` (fresh & replacement returning old `Half`), `try_put` (fresh, replacement, and OOM rollback), `get`/`get_mut`, `remove`/`remove_entry` (missing key, first/last removal, root collapse, node merge & borrow across >64 entries), `pop_first`/`pop_last`, and `destroy_empty` (plus a negative test confirming `destroy_empty` refuses non-empty maps and `drop(map)` is rejected for linear `V`).
- **Bootstrap & verification:**
  - Because `library/std` `.rt` files are hashed by `hash_compiler()`, rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Run `quest test` (`reference-check`, `rattle-proofs`) confirming `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Closes

- [#103](https://github.com/kixel-ai/rattle/issues/103)

## Related

- [Add proved consuming helpers for Vec and VecDeque of linear values](/quest/m1/linear-vec-and-vecdeque-consumers.md) - sibling `m1` linear-collection unblock (`#107`)
- [Expose fallible bounded collection operations and contracts for VecDeque, BTreeMap, BTreeSet, and Box](/quest/m1/fallible-bounded-collections-contracts.md) - sibling `m1` `BTreeMap` fallible collection quest (`#109`)
- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - open PR `#34` threads `A: Allocator` through `BTreeMap`; coordinate merges cleanly

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
