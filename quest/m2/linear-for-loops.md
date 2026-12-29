# [M] Allow linear for-loops via core::iter::DestroyEmpty

## Goal

Allow `for pat in items { ... }` to consume linear `IntoIterator` collections (`Vec<T>`, `VecDeque<T>`, `LinkedList<T>`, `HashMap<K, V>`, and `BTreeMap<K, V>` once [`/quest/m1/btreemap-linear-values.md`](/quest/m1/btreemap-linear-values.md) lands) with automatic `Iterator::remaining` termination and zero hand-written invariants or `destroy_empty()` calls (unblocking `moq-dev/moq#14932`'s `&mut`-capturing close loops), while rejecting early exits (`break`, `return`, `?`) at compile time.

Non-goals: adding stdlib closure helpers (`for_each_owned`/`try_for_each_owned`, rejected due to `&mut`-capturing `FnMut` proof boilerplate in `moq#14932`), hardcoding `while let Some(x) = items.pop()` heuristics in `proof-terms`, allowing `break`/`return`/`?` to abandon or call `destroy_empty()` on a non-empty linear iterator, or relaxing `Drop` bounds on non-empty linear collections.

## Plan

Decided 2026-12-29 (maintainer, `/quest-import` `#107`, superseding PR `#145`'s `m1/linear-vec-and-vecdeque-consumers.md`): ✅ implement linear `for`-loops via a `core::iter` `#[lang = "destroy_empty"]` trait + `typeck` `None`-arm desugaring (rejected: PR `#145`'s stdlib-only `for_each_owned`/`try_for_each_owned` closures because every motivating loop in `moq#14932` captures 1–3 `&mut` borrows where Rattle `FnMut` proofs require heavy manual `after.*`/`Folds` boilerplate; rejected: hardcoding `while let Some(x) = items.pop()` heuristics in `proof-terms`; rejected: closing `#107`).

- **Root cause grounded in the compiler and standard library:**
  - `Vec`, `VecDeque`, `LinkedList`, and `HashMap` `IntoIter` already omit `T: Drop` / `V: Drop` bounds ([`rattle/library/alloc/src/vec.rt:687-692`](/rattle/library/alloc/src/vec.rt#L687-L692), [`rattle/library/alloc/src/vec/into_iter.rt:126-176`](/rattle/library/alloc/src/vec/into_iter.rt#L126-L176), [`rattle/library/std/src/collections/vec_deque.rt:494-505`](/rattle/library/std/src/collections/vec_deque.rt#L494-L505), [`rattle/library/std/src/collections/vec_deque/iter.rt:53,262-280`](/rattle/library/std/src/collections/vec_deque/iter.rt#L262-L280), [`rattle/library/std/src/collections/linked_list/traits.rt:121-131`](/rattle/library/std/src/collections/linked_list/traits.rt#L121-L131), [`rattle/library/std/src/collections/hash_map/map.rt:618-633`](/rattle/library/std/src/collections/hash_map/map.rt#L618-L633), [`rattle/library/std/src/collections/hash_map/iter.rt:59,155`](/rattle/library/std/src/collections/hash_map/iter.rt#L155)).
  - `proof-terms` already provides trivial invariants (`has_trivial_invariants()` at [`rattle/compiler/proving/proof-terms/src/flow/loops.rt:233-239`](/rattle/compiler/proving/proof-terms/src/flow/loops.rt#L233-L239)) and automatic `remaining` measures (`measure_by_items()` + `answer_smaller()` at [`rattle/compiler/proving/proof-terms/src/flow/loops/items_left.rt:68-158,248-358`](/rattle/compiler/proving/proof-terms/src/flow/loops/items_left.rt#L68-L158)).
  - Only [`rattle/compiler/typeck/src/checker/iteration.rt:461-490`](/rattle/compiler/typeck/src/checker/iteration.rt#L461-L490) (`for_after_body`) desugars `None => break` leaving `iterator` unmoved, causing [`rattle/compiler/elaborate/src/drops.rt:231-385`](/rattle/compiler/elaborate/src/drops.rt#L231-L385) to reject linear iterators.
- **1. Add `#[lang = "destroy_empty"] pub trait DestroyEmpty: Iterator` and stdlib impls:**
  - Define proved `#[lang = "destroy_empty"] pub trait DestroyEmpty: Iterator` in [`rattle/library/core/src/iter/traits.rt`](/rattle/library/core/src/iter/traits.rt) with `fn destroy_empty(self)` requiring exhaustion matching [`rattle/library/core/specs/Traits/Iterator/Ending.antt:15-45`](/rattle/library/core/specs/Traits/Iterator/Ending.antt#L15-L45).
  - Implement `DestroyEmpty` and inherent `destroy_empty(self)` on `alloc::vec::IntoIter<T, A>`, `std::collections::vec_deque::IntoIter<T>`, `std::collections::linked_list::IntoIter<T>`, and `std::collections::hash_map::IntoIter<K, V>` (plus `std::collections::btree_map::IntoIter<K, V>` once linear).
- **2. Register `LangItem::DestroyEmpty` without breaking bootstrap:**
  - Register `LangItem::DestroyEmpty` in [`rattle/compiler/types/src/lang.rt:280-281,352`](/rattle/compiler/types/src/lang.rt#L280-L360), [`rattle/compiler/resolve/src/headers/lang.rt:73,123-124`](/rattle/compiler/resolve/src/headers/lang.rt#L73-L125), and `rattle/compiler/traits/`.
  - Keep lang-item lookup optional (`Option<ItemId>`) in `typeck` so pre-PR bootstrap binaries compile the new tree without a bootstrap migration break, and do not use linear `for` loops inside compiler crates before stage 1.
- **3. Desugar `None` arm in `typeck` (`for_after_body`) safely:**
  - In [`rattle/compiler/typeck/src/checker/iteration.rt:157-215,424-490`](/rattle/compiler/typeck/src/checker/iteration.rt#L424-L490) (`for_after_body`), call `self.solve()` before probing `LangItem::Drop`.
  - Leave `Implements::Yes` (`Drop`) iterators completely untouched so existing `for` loops with `break`/`return`/`?` have zero churn.
  - For `Implements::No` iterators implementing `DestroyEmpty`, desugar **inside the `None` arm** to `None => { DestroyEmpty::destroy_empty(iterator); break; }`.
  - **CRITICAL soundness invariant:** NEVER emit `destroy_empty` after the `loop`, or `break` in unproved builds would invoke `destroy_empty` on a non-empty iterator!
- **4. Drop elaboration and proof discharge:**
  - [`rattle/compiler/elaborate/src/drops.rt`](/rattle/compiler/elaborate/src/drops.rt) accepts normal exhaustion and `continue` while rejecting `break`, `return`, and `?` at compile time (in both proved and unproved builds).
  - [`rattle/compiler/proving/proof-terms/src/flow/loops/items_left.rt`](/rattle/compiler/proving/proof-terms/src/flow/loops/items_left.rt) discharges `destroy_empty`'s exhaustion precondition from `known.next.ensures` (`YieldsFirst`).
- **5. Verification & bootstrap:**
  - Add positive and negative compile + proof tests (matching [`rattle/compiler/proving/proof-terms/tests/examples/recursion/for_loops/src/lib.rt`](/rattle/compiler/proving/proof-terms/tests/examples/recursion/for_loops/src/lib.rt)) covering empty/single/many elements, nested linear types, `&mut`-mutating loop bodies, `continue`, compile-time refusal of `break`/`return`/`?`, and compile-time refusal when an owner struct adds an unconsumed linear field.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#107](https://github.com/kixel-ai/rattle/issues/107)

## Related

- [Support linear values in BTreeMap insert, try_put, remove, remove_entry, pop_first, and pop_last](/quest/m1/btreemap-linear-values.md) - sibling linear-collection unblock (`#103`)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
