# [S] Expose std::vec::Gap with safe zero-allocation editing API

## Goal

Re-export `alloc::Gap<T, A>` as `std::vec::Gap<T, A>` with an audited, zero-allocation (`no_more`) public constructor, accessor, and in-place editor API—coordinating with PR `#32`'s strengthened `neighbors_mut` contract while keeping leaking/allocating `widen` internal—so downstream `snek` crates (`moq-dev/metrics` run coalescing / compaction) can prove in-place vector compaction without auxiliary allocations.

Non-goals: exposing the leaking/allocating `widen` method (`heap_aborts`), exposing low-level split helpers (`tight`, `is_tight`, `move_first`, `pass_first`, `settle_first`), or refreshing downstream `snek` `std.rti` bundles (cross-repo work in `kixel-ai/rattle2`).

## Plan

Decided 2026-12-28 (maintainer, `/quest-import` `#91`): ✅ plan `[S]` in `m4` (deduplicating `#94`'s `Gap` bullet): re-export `alloc::Gap<T, A>` as `std::vec::Gap<T, A>` and make the safe `no_more` constructor/accessor/editor methods `pub` (`new`, `kept`, `first`, `last_kept`, `neighbors_mut`, `take_first`, `take_last`, `drop_middle`, `push`, plus `ensures room { result.room ≡ 0 }` on `whole`), keeping leaking/allocating `widen` (`heap_aborts`) and low-level split helpers (`tight`, `is_tight`, `move_first`, `pass_first`, `settle_first`) `pub(super)` (rejected: bare one-line re-export without exposing methods; placing in `m1`; exposing split helpers now; closing `#91`).

- **Re-export `Gap<T, A>` in `std::vec` and update stale spec comment:**
  - `alloc` already re-exports `pub use vec::gap::Gap;` at [`rattle/library/alloc/src/lib.rt`](/rattle/library/alloc/src/lib.rt#L18-L19) (`pub(crate) mod gap;` at [`rattle/library/alloc/src/vec.rt`](/rattle/library/alloc/src/vec.rt#L13)), while [`rattle/library/std/src/vec.rt`](/rattle/library/std/src/vec.rt#L7) only does `pub use ::alloc::vec::*;`. Add `pub use ::alloc::Gap;` in `std/src/vec.rt`.
  - [`rattle/library/std/specs/Lib.antt`](/rattle/library/std/specs/Lib.antt#L26) already re-exports `pub use Rattle.alloc.specs.Runs as runs`; update the stale doc comment in [`rattle/library/alloc/specs/Runs.antt`](/rattle/library/alloc/specs/Runs.antt#L4) (`No public contract names these.`).
- **Audit and widen safe `no_more` method visibility on `Gap<T, A>` ([`rattle/library/alloc/src/vec/gap.rt`](/rattle/library/alloc/src/vec/gap.rt#L41-L281)):**
  - Currently 8 methods are `pub` (`whole` `:51`, `close` `:68`, `len` `:79`, `is_empty` `:86`, `middle` `:106`, `first_mut` `:129`, `drop_first` `:172`, `keep_first` `:211`) and 15 are `pub(super)`.
  - Make `pub`: `new` (`:43`), `kept` (`:93`), `first` (`:113`), `last_kept` (`:121`), `neighbors_mut` (`:141`), `take_first` (`:150`), `take_last` (`:162`), `drop_middle` (`:186`), and `push` (`:198`), and add `ensures room { result.room ≡ 0 }` to `whole` (`:51`).
  - Keep `widen` (`:268`, allowed `heap_aborts` in [`rattle/library/alloc/specs/Allows.antt`](/rattle/library/alloc/specs/Allows.antt#L90-L91) and documented to leak any remaining middle) and `tight` (`:58`), `is_tight` (`:100`), `move_first` (`:221`), `pass_first` (`:233`), and `settle_first` (`:246`) `pub(super)`.
  - Coordinate with open PR `#32` ([`proved-stdlib-contracts-and-condvar-timeout.md`](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md), which strengthens `neighbors_mut` with `first`/`last`/`writes_back`); if implementing before PR `#32` merges, carry or avoid conflicting with its `neighbors_mut` contract.
- **Verification & bootstrap:**
  - Add an in-place run-coalescing / compaction proof test using `std::vec::Gap` under `no_more` (exercising `whole`, `neighbors_mut`, `push`, `take_first`, `drop_middle`, and `close`).
  - Because editing `library/{alloc,std}` changes `hash_compiler`, rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms. (Downstream `snek` `std.rti` bundle refresh belongs in `kixel-ai/rattle2`.)

## Closes

- https://github.com/kixel-ai/rattle/issues/91

## Related

- https://github.com/kixel-ai/rattle/issues/94 - deduplicated `Gap` visibility item from `#94` into this quest
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - PR `#32` strengthens `Gap::neighbors_mut`'s contract
- [Complete stdlib slot, slice, Vec::try_with_capacity, arena::local::Bump, and Zeroable ergonomics](/quest/m4/stdlib-slot-slice-vec-and-arena-ergonomics.md) - sibling `m4` stdlib ergonomics quest

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
