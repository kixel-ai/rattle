# [S] Add proved consuming helpers for Vec and VecDeque of linear values

## Goal

Eliminate repetitive hand-written `while let Some(it) = v.pop()` loop invariants, length measures, and trailing `destroy_empty()` calls when draining `Vec<T, A>` or `VecDeque<T>` of linear (non-`Drop`) values (blocking `moq-dev/moq#14932`) by adding zero-compiler-change, proved consuming helpers (`for_each_owned` / `try_for_each_owned`, or matching idiomatic names) on `alloc::vec::Vec<T, A>`, `alloc::collections::VecDeque<T, A>`, and `std::collections::VecDeque<T>` that own the collection, consume every element exactly once, prove termination from length, destroy the empty buffer, and on `Err(e)` return `(e, remaining_collection)` so no linear value can ever be lost.

Non-goals: adding special-cased compiler loop recognition or default `while let Some(x) = v.pop()` prover invariants/measures, silently swallowing early exits (`break`/`?`/errors) on linear collections, or relaxing `Drop` on `Vec::IntoIter` for non-`Drop` elements.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#107`): ✅ solve `#107` via zero-compiler-change proved stdlib consuming helpers (`for_each_owned` and `try_for_each_owned` returning `(E, Self)` on error) on `Vec` and `VecDeque` rather than compiler-recognized consuming `for` loops or implicit `while let` default invariants/measures (rejected: compiler prover special cases requiring syntax/prover changes and complex early-exit semantics).

- **Add proved linear-safe consumers to `alloc::vec::Vec<T, A>` ([`rattle/library/alloc/src/vec/`](/rattle/library/alloc/src/vec.rt)):**
  - Add `pub fn for_each_owned<F>(mut self, mut f: F)` (no `T: Drop` bound; `A: Drop`, `F: FnMut(T) + Unconditional + Drop` or explicit `F-FnMut.pre`/`post`/`total_if`/`allows` propagation matching `Vec`'s existing closure contracts):
    - Consumes elements in deterministic order (front-to-back or back-to-front — document and specify exact order in `ensures`; popping from back is O(n) with zero shifting, or front-to-back via `Gap`/index move in O(n) — prefer O(n) front-to-back via internal pointer/buffer walk or `into_parts` so `Vec` and `VecDeque` both process elements in natural order `0..len` without O(n^2) `remove(0)`!).
    - Proves `total_if` from element-wise closure totality (`length self` termination measure proved once inside `alloc`), propagates `panics_only_if` / `allows` (compatible with `#![never_panics]` and `limited_to { fallible_allocations }` for `Global`, and `limited_to { no_more }` for allocator-generic `Vec<T, A>` with a non-syscall `A`), and calls `destroy_empty()` before returning so callers never need a manual loop invariant, measure, or `destroy_empty()`.
  - Add `pub fn try_for_each_owned<E, F>(self, f: F) -> Result<(), (E, Self)>` (no `T: Drop` or `E: Drop` bound):
    - On `Ok(())`, consumes all elements and frees the empty buffer.
    - On first `Err(e)`, stops and returns `Err((e, remaining))` holding every unconsumed linear element in exact remaining order (preserving ownership with zero dropped elements!).
- **Add matching proved linear-safe consumers to `alloc::collections::VecDeque<T, A>` ([`rattle/library/alloc/src/collections/vec_deque.rt`](/rattle/library/alloc/src/collections/vec_deque.rt)) and `std::collections::VecDeque<T>` ([`rattle/library/std/src/collections/vec_deque.rt`](/rattle/library/std/src/collections/vec_deque.rt)):**
  - `std::collections::VecDeque<T>` pops front in O(1) (`pop_front`) and finishes with `destroy_empty()` (verify/add `destroy_empty(self)` on `alloc::collections::VecDeque<T, A>` and `std::collections::VecDeque<T>` if either lacks it).
  - Budget `Allows.antt` accurately for buffer deallocation: keep `no_more` in [`rattle/library/alloc/specs/Allows.antt`](/rattle/library/alloc/specs/Allows.antt) for allocator-generic `alloc::vec::Vec<T, A>` and `alloc::collections::VecDeque<T, A>` (whose deallocation flows through `A-Allocator.deallocate-allows`), and budget `fallible_allocations` (zero heap aborts) in [`rattle/library/std/specs/Allows.antt`](/rattle/library/std/specs/Allows.antt) for `std::collections::VecDeque<T>` (because `destroy_empty` drops `Slots<T>` / `Global`, which is budgeted `fallible_allocations` at [`alloc/specs/Allows.antt:53`](/rattle/library/alloc/specs/Allows.antt#L53) since `munmap` is outside `no_more` per `Mode.antt:117`).
- **Verification & bootstrap:**
  - Add proved caller tests under `#![never_panics]` and `#![total]` using a linear non-`Drop` element type (mirroring `moq-lite-01..07`'s `Vec<Source>`, `VecDeque<Hosted>`, `Vec<Owed>` close pattern) covering: empty, single, and multi-element collections, nested linear owners (confirming adding a new linear field still forces consuming it explicitly), `try_for_each_owned` early error returning the exact remaining linear elements, `limited_to { fallible_allocations }` compatibility for `Global`-backed `Vec` and `std::collections::VecDeque`, and `limited_to { no_more }` compatibility for allocator-generic `Vec<T, A>` with a `no_more` allocator.
  - Because `library/{alloc,std}` `.rt` files change `hash_compiler()`, rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#107](https://github.com/kixel-ai/rattle/issues/107)

## Related

- [Support linear values in BTreeMap insert, try_put, remove, remove_entry, pop_first, and pop_last](/quest/m1/btreemap-linear-values.md) - sibling `m1` linear-collection unblock (`#103`)
- [Expose std::vec::Gap with safe zero-allocation editing API](/quest/m4/expose-std-vec-gap.md) - related O(n) in-place `Vec` editing (`PR #117`)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
