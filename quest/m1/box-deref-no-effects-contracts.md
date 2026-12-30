# [S] Give Box deref and borrowing accessors exact no_effects contracts

## Goal

Give `Box<T, A>`'s non-allocating accessors (`Deref::deref`, `DerefMut::deref_mut`, `Box::{as_ref, as_mut, leak}`) and `vec::at_mut` exact `limited_to (λ _ _. no_effects)` contracts in `rattle/library/alloc`—matching `Vec<T, A>`—and narrow `AsRef`, `AsMut`, `ToTarget`, `IntoIterator for &Box<[T; N]>`/`&mut Box<[T; N]>`, `std::borrow::Borrow<&T> for Box<T>`, and `BTreeMap::{find_mut, get_mut}` to `no_more` in `specs/Allows.antt` (permitting caller `Ord`/`Sought` key-comparison effects on `find_mut`/`get_mut` while eliminating the `Global-Allocator-MayDo` leak), so steady-state `Box<T, Global>` dereferencing (e.g. `moq-dev/kodecs#840` `kodecs-opus` `encode`/`decode`) proves under `no_more` while keeping `Box<T, Global>::drop` honestly `fallible_allocations`, with zero compiler/model changes and zero new axioms.

Non-goals: adding a compiler or proof-system concrete-`Global` model special case, or marking `Box<T, Global>::drop` as `no_more` (unsound: `Global::deallocate -> heap::deallocate -> unmap_pages` is `on_world` = `fallible_allocations` in [`rattle/logic/descriptions/src/Mode.antt:119-147`](/rattle/logic/descriptions/src/Mode.antt#L119-L147), consistent with `Vec`, `VecDeque`, `BTreeMap`, `HashMap`, and `String` `Drop`; `kodecs-opus` steady-state `encode`/`decode` only deref/deref_mut `Box` fields and never drop a `Box`).

## Plan

Decided 2026-12-29 (maintainer, `/quest-import` `#144`): ✅ fix the `Global-Allocator-MayDo` leak purely in `rattle/library/{alloc,std}` via `limited_to (λ _ _. no_effects)` (matching `Vec<T, A>` at [`rattle/library/alloc/src/vec.rt:169-196`](/rattle/library/alloc/src/vec.rt#L169-L196), [`445-461`](/rattle/library/alloc/src/vec.rt#L445-L461)) plus bonus `vec::at_mut`, keeping `Box<T, Global>::drop` honestly `fallible_allocations` (rejected: compiler concrete-`Global` model special case; unsoundly marking `Box<T, Global>::drop` `no_more`; folding into `fallible-bounded-collections-contracts.md`; closing `#144`).

- **Root cause:**
  - [`rattle/library/alloc/specs/Allows.antt:28-29`](/rattle/library/alloc/specs/Allows.antt#L28-L29) already lists `Deref` and `DerefMut` for `Box<T, A>` as `no_more`, which generates `keeping_to no_more (any_among [bounds-MayDo])` ([`rattle/compiler/proving/statements/src/functions/guarantees.rt:331-342`](/rattle/compiler/proving/statements/src/functions/guarantees.rt#L331-L342), [`rattle/compiler/proving/statements/src/functions/allowances.rt:440-496`](/rattle/compiler/proving/statements/src/functions/allowances.rt#L440-L496)), leaking `A-Allocator-MayDo` (`fallible_allocations` for `Global`) into pure pointer-load methods.
- **Give `Box<T, A>` accessors and `vec::at_mut` exact `no_effects` contracts in `rattle/library/alloc`:**
  - Follow `Vec<T, A>` ([`rattle/library/alloc/src/vec.rt:171-196`](/rattle/library/alloc/src/vec.rt#L171-L196), [`361`](/rattle/library/alloc/src/vec.rt#L361), [`445-461`](/rattle/library/alloc/src/vec.rt#L445-L461), [`rattle/library/alloc/proofs/Vec/Borrowing.antt:187-310`](/rattle/library/alloc/proofs/Vec/Borrowing.antt#L187-L310)):
    - Add `spec { λ run. limited_to (λ _ _. no_effects) this-clauses run }` (with binder arity matching each signature, i.e., `λ _ _ _. no_effects` for two-argument `vec::at_mut`) to `Box<T, A>::{deref, deref_mut, as_ref, as_mut, leak}` ([`rattle/library/alloc/src/boxed.rt:116-196`](/rattle/library/alloc/src/boxed.rt#L116-L196)) and `vec::at_mut` ([`rattle/library/alloc/src/vec.rt:368`](/rattle/library/alloc/src/vec.rt#L368)).
    - Update the hand proofs in [`rattle/library/alloc/proofs/Boxed/Functions.antt:315-452`](/rattle/library/alloc/proofs/Boxed/Functions.antt#L315-L452) (`deref-by_hand`, `leak-by_hand`, `deref_mut-by_hand`) and [`rattle/library/alloc/proofs/Vec/Borrowing.antt`](/rattle/library/alloc/proofs/Vec/Borrowing.antt).
    - List `AsRef`, `AsMut`, `ToTarget`, and `IntoIterator` for `&Box<[T; N]>` / `&mut Box<[T; N]>` ([`rattle/library/alloc/src/boxed.rt:163-173`](/rattle/library/alloc/src/boxed.rt#L163-L173), [`205-224`](/rattle/library/alloc/src/boxed.rt#L205-L224), [`362-384`](/rattle/library/alloc/src/boxed.rt#L362-L384)) as `no_more` in [`rattle/library/alloc/specs/Allows.antt:25-33`](/rattle/library/alloc/specs/Allows.antt#L25-L33).
  - Optionally narrow `Box<T, A>::drop` ([`rattle/library/alloc/src/boxed.rt:275-305`](/rattle/library/alloc/src/boxed.rt#L275-L305), [`rattle/library/alloc/proofs/Boxed/Dropping.antt:70-171`](/rattle/library/alloc/proofs/Boxed/Dropping.antt#L70-L171)) via `limited_to` to `T-Drop.drop-allows ∪ A-Allocator.deallocate-allows ∪ A-Drop.drop-allows` so zero-dealloc custom allocators (e.g. arenas) prove `no_more` while `Box<T, Global>::drop` remains honestly `fallible_allocations`.
- **Narrow downstream `std` `Allows.antt` entries that were blocked by `Box::deref` and `vec::at_mut`:**
  - Narrow [`rattle/library/std/specs/Allows.antt:16`](/rattle/library/std/specs/Allows.antt#L16) (`borrow::impl-Borrow-q-T-for-Box-T`, [`rattle/library/std/src/borrow.rt:162-173`](/rattle/library/std/src/borrow.rt#L162-L173)) from `fallible_allocations` to `no_more`.
  - Narrow `collections::btree_map::{by_key::find_mut, by_key::impl-RawMap-K-V::get_mut_by, impl-BTreeMap-K-V::get_mut, raw::impl-RawMap-K-V-2::get_mut}` ([`rattle/library/std/specs/Allows.antt:37,39,46,64`](/rattle/library/std/specs/Allows.antt#L37-L64), [`rattle/library/std/src/collections/btree_map/by_key.rt:41,191-218`](/rattle/library/std/src/collections/btree_map/by_key.rt#L191-L218)) from `fallible_allocations` to `no_more`.
- **Verification & bootstrap:**
  - Add positive tests proving `Box<T, Global>` `deref`/`deref_mut`/`as_ref`/`as_mut`/`Borrow` (and `BTreeMap::get_mut`) under `limited_to { no_more }` with constructors and `Drop` kept at `fallible_allocations`, plus a custom zero-dealloc allocator `Box::drop` test if `Box<T, A>::drop` is narrowed.
  - Add negative tests confirming `Box<T, Global>::drop` is refused under `limited_to { no_more }` and an allocating `T::Drop` inside `Box` is refused under `limited_to { no_more }`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#144](https://github.com/kixel-ai/rattle/issues/144)

## Related

- [Expose try_clone, Box::try_new, and missing Allows.antt contracts for VecDeque, BTreeMap, BTreeSet, and Box](/quest/m1/fallible-bounded-collections-contracts.md) - sibling `m1` `Allows.antt` / `Box` quest
- [Stabilize specs/Allows.antt parsing and lift limited_to placement and composition restrictions](/quest/m2/ergonomic-allows-and-limited-to.md) - general `Allows.antt` / `limited_to` ergonomics

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
