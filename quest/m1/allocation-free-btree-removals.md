# [M] Make BTreeMap and BTreeSet removals OOM-abort-free without infallible refill allocations

## Goal

Eliminate the infallible heap allocations in `BTreeMap` / `BTreeSet` removal rebalancing (`Node::mend -> refill` in [`rattle/library/std/src/collections/btree_map/node.rt:200-225`](/rattle/library/std/src/collections/btree_map/node.rt#L200-L225)) so `BTreeMap::{remove, remove_entry, pop_first, pop_last}` and `BTreeSet::{remove, pop_first, pop_last}` can never abort on OOM and prove under `fallible_allocations` in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt), completing `moq-dev/kodecs#820` (`#109`) with zero public signature breakage and zero new axioms.

Non-goals: wrapping `remove`/`pop_first`/`pop_last` in `Result` return types (removals must succeed without allocating or gracefully preserve a valid tree on OOM), duplicating `try_clone`/`Box::try_new`/`VecDeque` and BTree lookup `Allows.antt` entries (owned by [`/quest/m1/alloc-std-fallible-and-no-effects-contracts.md`](/quest/m1/alloc-std-fallible-and-no-effects-contracts.md)), or relaxing `V: Drop` for linear values (owned by [`/quest/m1/btreemap-linear-values.md`](/quest/m1/btreemap-linear-values.md), coordinate edits cleanly).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#109`): ✅ give B-tree removal rebalancing its own `[M]` `m1` quest as the sole `## Closes` owner of [#109](https://github.com/kixel-ai/rattle/issues/109), replacing infallible `Node::refill` allocations with OOM-safe rebalancing so `kodecs-srt` and other `limited_to { fallible_allocations }` crates can prove `BTreeMap`/`BTreeSet` removals without heap aborts (rejected: claiming removals are already non-allocating; leaving `BTreeMap::remove` permanently aborting on OOM in `kodecs-srt`; wrapping `remove` in a fallible `Result` return type).

- **Root cause grounded in `rattle/library/std/src/collections/btree_map/`:**
  - `Node::remove_at`, `pop_first`, and `pop_last` call `mend -> refill` ([`node.rt:200-225`](/rattle/library/std/src/collections/btree_map/node.rt#L200-L225)), which allocates infallibly in two paths:
    1. **Splitting a large sibling:** `split_child` -> `split` -> `Row::split_off` -> `Row::with_capacity` ([`row.rt:412`](/rattle/library/std/src/collections/btree_map/row.rt#L412)) -> `Block::new` ([`block.rt:56-62`](/rattle/library/std/src/collections/btree_map/block.rt#L56-L62), calls `out_of_memory()`), plus `tail` -> `Vec::with_capacity` ([`node.rt:338`](/rattle/library/std/src/collections/btree_map/node.rt#L338)) for inner nodes.
    2. **Merging two children:** `merge_children` -> `merge` ([`node.rt:180-196`](/rattle/library/std/src/collections/btree_map/node.rt#L180-L196)) -> `Row::append` -> `move_tail` -> `reserve` ([`room.rt:236-238`](/rattle/library/std/src/collections/btree_map/room.rt#L236-L238), calls `out_of_memory()` when the target row lacks room), plus `self.children.append` growing the child `Vec`.
- **Replace infallible `Node::refill` with OOM-abort-free rebalancing:**
  - Make sibling rebalancing and merging fallible/in-place rather than calling `out_of_memory()`:
    - When a sibling has `> LEAST` entries, rotate/steal entry (and child) directly across the parent separator into the sparse node using existing capacity (or `try_reserve`), avoiding allocating a temporary third node via `split_child` whenever possible.
    - When merging two small siblings (`try_merge`), use fallible `try_reserve` on the destination `Row` and child `Vec` (succeeding with zero allocation whenever capacity already fits, e.g. capacity `MOST`).
    - If an allocation in `try_refill` fails under OOM (either a shrunk row needing growth or a child `Vec` unable to grow), leave the node safely under-filled (or prune only empty nodes via `shrink`) and update the tree balance invariant in `rattle/library/std/specs/Collections/Nodes/Balance.antt` + `RawTree.antt` (or ensure every `Row`/`children` retains sufficient capacity for in-place steal/merge without allocation — evaluate which proof is smaller and cleaner while keeping `insert`/`try_put`/`remove` height bounds and `IsValid` intact!).
- **Budget removals in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt):**
  - Add `fallible_allocations` (or `no_more` where no deallocation occurs) entries in `rattle/library/std/specs/Allows.antt` for `BTreeMap::{remove, remove_entry, pop_first, pop_last}` and `BTreeSet::{remove, pop_first, pop_last}` (and their internal `Node`/`RawMap`/`Sorted` removal helpers).
- **Verification & bootstrap:**
  - Add proved tests under `limited_to { fallible_allocations }` exercising multi-level `BTreeMap` and `BTreeSet` removals (`remove`, `remove_entry`, `pop_first`, `pop_last`) across >128 entries, including sibling-steal, node-merge, root-collapse, and OOM-injected rebalancing cases, proving zero `heap_aborts`, exact key/value preservation, and valid B-tree ordering.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Required

- [Alloc & std collection contracts: try_clone, Box/Vec no_effects & limited_to, and BTree/VecDeque Allows.antt](/quest/m1/alloc-std-fallible-and-no-effects-contracts.md) - consolidated `m1` quest covering `#109` part 1 (`try_clone`, `Box::try_new`, `Allows.antt`); land first so `#109` closes only once all parts of `#109` are done

## Closes

- [#109](https://github.com/kixel-ai/rattle/issues/109)

## Related

- [Support linear values in BTreeMap insert, try_put, remove, remove_entry, pop_first, and pop_last](/quest/m1/btreemap-linear-values.md) - sibling `m1` quest editing `btree_map/editing.rt`, `node.rt`, and `fallible.rt` (`#103`); coordinate cleanly
- [Parameterize HashMap, HashSet, BTreeMap, and BTreeSet by A: Allocator](/quest/m4/allocator-generic-maps-and-sets.md) - downstream `m4` quest threading `A: Allocator` through `BTreeMap`/`BTreeSet`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
