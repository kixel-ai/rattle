# [M] Complete stdlib slot, slice, Vec::try_with_capacity, arena::local::Bump, and Zeroable ergonomics

## Goal

Close stdlib slot, slice, vector, and local-arena ergonomics gaps by re-exporting missing `core::slot` and curated `core::slice` helpers in `alloc`/`std` (including `sort::{Order, ByOrd, By, ByKey}`), adding `limited_to no_effects` and `allocate_zeroed`/`reallocate` overrides to `arena::local::Bump`, adding `Vec::try_with_capacity` and `Vec::try_with_capacity_in`, and adding proved `Zeroable` impls for concrete `Simd<T, N>` and primitive byte/word arrays without weakening or breaking `Zeroable`.

Non-goals: exposing `std::vec::Gap` (tracked in [`expose-std-vec-gap.md`](/quest/m4/expose-std-vec-gap.md)), duplicating `alloc::slot::Slots<T, A>` (owned by open PR `#34`'s rollover of [`seeded-build-hasher-and-fallible-collections.md`](/quest/m1/seeded-build-hasher-and-fallible-collections.md); file a narrow follow-up for `std::collections::VecDeque<T, A>` only after PR `#34` merges if not covered), or adding a breaking `zero_value_as` ghost law to `Zeroable` for generic `[T; N]`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-import` `#94`): ✅ plan deduplicated `#94` ergonomics items in `m4` (deduplicating `Gap` to [`expose-std-vec-gap.md`](/quest/m4/expose-std-vec-gap.md) and leaving `Slots<T, A>` to open PR `#34`'s rollover of [`seeded-build-hasher-and-fallible-collections.md`](/quest/m1/seeded-build-hasher-and-fallible-collections.md)), adding proved `Zeroable` impls for concrete `Simd<T, N>` and primitive byte/word arrays rather than breaking `Zeroable` with a new `zero_value_as` ghost law for generic `[T; N]` (rejected: changing `Zeroable`'s trait contract and breaking downstream user impls).

- **Re-export missing `core::slot` helpers through `alloc::slot` -> `std::slot`:**
  - [`rattle/library/core/src/slot.rt`](/rattle/library/core/src/slot.rt#L8-L11) & [`#L127`](/rattle/library/core/src/slot.rt#L127) and [`rattle/library/core/src/slice/slots.rt`](/rattle/library/core/src/slice/slots.rt#L79-L282) export 15 public items, while [`rattle/library/alloc/src/slot.rt`](/rattle/library/alloc/src/slot.rt#L6) omits the 7 helpers `take_array`, `copy_from`, `clone_from`, `clone_in_bulk`, `clones_in_bulk`, `fill`, and `fill_in_bulk`.
  - Add those 7 re-exports to `alloc/src/slot.rt` ([`rattle/library/std/src/slot.rt`](/rattle/library/std/src/slot.rt#L6) already does `pub use ::alloc::slot::*;`).
- **Re-export curated `core::slice` helpers in `std::slice`:**
  - Compare [`rattle/library/std/src/slice.rt`](/rattle/library/std/src/slice.rt#L10-L16) against [`rattle/library/core/src/slice.rt`](/rattle/library/core/src/slice.rt#L28) & [`#L36-L52`](/rattle/library/core/src/slice.rt#L36-L52).
  - Re-export `are_bytes` ([`views.rt`](/rattle/library/core/src/slice/views.rt#L56)), `chunk_at_mut` and `copy_chunk_at` ([`arrays.rt`](/rattle/library/core/src/slice/arrays.rt#L123-L135)), `copy_run`, `fill_bytes`, and `fill_copies` ([`copying.rt`](/rattle/library/core/src/slice/copying.rt#L40-L71)), `GetDisjointMutIndex` ([`disjoint.rt`](/rattle/library/core/src/slice/disjoint.rt#L30)), `words::{find_byte, rfind_byte}` ([`words.rt`](/rattle/library/core/src/slice/words.rt#L31-L39); update the stale comment at [`words.rt`](/rattle/library/core/src/slice/words.rt#L4)), and `sort::{sort_stably, spare_len, sort_heap, Order, ByOrd, By, ByKey}` ([`sort.rt`](/rattle/library/core/src/slice/sort.rt#L17-L19) — `Order`/`By*` are required for `sort_stably`/`sort_heap` to be callable through `std::slice`).
- **Complete `arena::local::Bump` `Allocator` impl:**
  - [`rattle/library/arena/src/local.rt`](/rattle/library/arena/src/local.rt#L96-L124) currently omits `limited_to no_effects` and the `allocate_zeroed`/`reallocate` overrides present on `arena::Bump` in [`rattle/library/arena/src/lib.rt`](/rattle/library/arena/src/lib.rt#L94-L156). Mirror `arena::Bump`'s `limited_to no_effects` contracts and `allocate_zeroed`/`reallocate` overrides on `arena::local::Bump` and verify `bazel build //library/arena`.
- **Add `Vec::try_with_capacity` and `Vec::try_with_capacity_in`:**
  - Both constructors are missing across [`rattle/library/alloc/src/vec.rt`](/rattle/library/alloc/src/vec.rt#L97-L149), [`rattle/library/alloc/src/vec/fallible.rt`](/rattle/library/alloc/src/vec/fallible.rt#L1-L60), [`rattle/library/third_party/rust/alloc/src/vec/editing.rt`](/rattle/library/third_party/rust/alloc/src/vec/editing.rt), and [`rattle/library/alloc/src/vec/growing.rt`](/rattle/library/alloc/src/vec/growing.rt) (compare `Slots::try_with_capacity`, `VecDeque::try_with_capacity(_in)`, and `HashMap::try_with_capacity`). Add and prove both under `fallible_allocations` / allocator error contracts.
- **Add proved `Zeroable` impls for concrete `Simd<T, N>` and primitive arrays:**
  - [`rattle/library/alloc/src/vec/zeroed.rt`](/rattle/library/alloc/src/vec/zeroed.rt#L12-L20) & [`#L65-L243`](/rattle/library/alloc/src/vec/zeroed.rt#L65-L243) and [`rattle/library/alloc/proofs/Vec/Zeroed.antt`](/rattle/library/alloc/proofs/Vec/Zeroed.antt#L71-L579) currently cover 15 scalar primitives (`bool`, `u8`..`u128`, `usize`, `i8`..`i128`, `isize`, `f32`, `f64`), and `Zeroable` has no `zero_value_as` ghost law (downstream user impls exist, e.g., [`rattle/library/std/tests/zeroed/src/main.rt`](/rattle/library/std/tests/zeroed/src/main.rt#L21)).
  - Keep `Zeroable`'s trait definition backwards-compatible and implement and prove `allocate_zeroed`-backed `Zeroable` for concrete `Simd<T, N>` across supported scalar lanes (`SimdElement`) and lane counts (`LaneCount<1|2|4|8|16|32|64>` in [`rattle/library/core/src/simd.rt`](/rattle/library/core/src/simd.rt#L59-L87)) and primitive byte/word arrays (`[u8; N]`, `[u16; N]`, `[u32; N]`, `[u64; N]`, `[i8; N]`..`[i64; N]`, `[usize; N]`, `[isize; N]`).
- **Verification & bootstrap:**
  - Add proof and compile tests exercising the new `std::slot` helpers, `std::slice` re-exports (including `sort_stably` via `std::slice::sort::ByOrd`), `arena::local::Bump` under `no_effects`, `Vec::try_with_capacity(_in)`, and `Zeroable` for `Simd<T, N>` and primitive arrays.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//library/arena`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [#94](https://github.com/kixel-ai/rattle/issues/94) - parent issue (closed by [`stdlib-io-time-pipe-signal-contracts.md`](/quest/m4/stdlib-io-time-pipe-signal-contracts.md))
- [Expose std::vec::Gap with safe zero-allocation editing API](/quest/m4/expose-std-vec-gap.md) - deduplicated `Gap` item from `#94`
- [Complete Instant::try_now, env::try_args, pipe, Signals::try_wait, and PollFn contracts](/quest/m4/stdlib-io-time-pipe-signal-contracts.md) - sibling `m4` quest owning `## Closes` for `#94`
- [Fix seeded BuildHasher contracts and finish fallible/allocator stdlib collection APIs](/quest/m1/seeded-build-hasher-and-fallible-collections.md) - open PR `#34` owns `Slots<T, A>` rollover

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//library/arena`, `//compiler:proved`, and `//compiler:verdicts`
