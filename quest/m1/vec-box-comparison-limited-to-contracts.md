# [S] Give Vec<T, A> and Box<T, A> comparison impls exact effect-polymorphic limited_to contracts

## Goal

Give `Vec<T, A>` and `Box<T, A>` `PartialEq`, `PartialOrd`, and `Ord` impls exact effect-polymorphic `limited_to` contracts in `rattle/library/alloc`—preserving element comparison effects while excluding unused `A-Allocator-MayDo`, matching `Vec::try_zeroed`'s `limited_to` pattern—and narrow `std`'s `FromUtf8Error::impl-PartialEq` back to `no_more`, so derived `PartialEq`/`PartialOrd`/`Ord` over `Vec<T, Global>` and `Box<T, Global>` (e.g. `moq-dev/metrics#47`) prove under `("", no_more)` with zero new axioms.

Non-goals: adding `limited_to` on generic trait method `Hash::hash<H: Hasher>` (blocked on [`/quest/m2/ergonomic-allows-and-limited-to.md`](/quest/m2/ergonomic-allows-and-limited-to.md) / PR `#128` because [`rattle/compiler/proving/statements/src/traits/generic_methods.rt:117-128`](/rattle/compiler/proving/statements/src/traits/generic_methods.rt#L117-L128) currently rejects `limited_to` on generic methods), adding compiler-wide body-driven effect inference (breaks separate compilation / `.contracts` stability), exempting `Vec<T, Global>` comparisons from custom `T::eq` effects, changing `Vec::drop`/`Box::drop` (`fallible_allocations`), or fixing Rust-dialect `LoosePartialEq`/`LoosePartialOrd`/`LooseOrd` (slated for deletion under [`VISION.md`](/VISION.md)).

## Plan

Decided 2026-12-29 (triage, `/quest-import` `#148`): ✅ plan as standalone `[S]` `m1` quest using effect-polymorphic `limited_to` contracts on `Vec<T, A>` and `Box<T, A>` `PartialEq`/`PartialOrd`/`Ord` in `rattle/library/alloc` and narrowing `FromUtf8Error::impl-PartialEq` to `no_more` (alternatives: folding into `#144` or [`/quest/m1/fallible-bounded-collections-contracts.md`](/quest/m1/fallible-bounded-collections-contracts.md) rejected to keep scopes sharp and because `#144` uses constant `no_effects` whereas `#148` uses effect-polymorphic `limited_to`; inline `[XS]` fix rejected because `library/alloc` `.rt` edits require `./bootstrap.sh build/rattle` + full `rattle-proofs`; automatic compiler unused-bound pruning rejected for `.contracts` stability; blanket `Vec<T, Global>` exemption rejected as unsound).

- **Root cause:**
  - [`rattle/library/alloc/specs/Allows.antt:31-33`](/rattle/library/alloc/specs/Allows.antt#L31-L33) and [`Allows.antt:107-109`](/rattle/library/alloc/specs/Allows.antt#L107-L109) already list `Ord`/`PartialEq`/`PartialOrd` on `Box<T, A>` ([`rattle/library/alloc/src/boxed.rt:309-327`](/rattle/library/alloc/src/boxed.rt#L309-L327)) and `Vec<T, A>` ([`rattle/library/alloc/src/vec.rt:657-675`](/rattle/library/alloc/src/vec.rt#L657-L675)) as `no_more`, which generates `keeping_to no_more (any_among [T-<Trait>-MayDo, A-Allocator-MayDo])` ([`rattle/compiler/proving/statements/src/functions/guarantees.rt:332-343`](/rattle/compiler/proving/statements/src/functions/guarantees.rt#L332-L343)).
  - That leaks `Global`'s `fallible_allocations` into `Vec<T, Global>::eq` and `Box<T, Global>::eq` even though `self.alloc` is never called (`Vec::deref` already has `limited_to (λ _ _. no_effects)` at [`rattle/library/alloc/src/vec.rt:445-451`](/rattle/library/alloc/src/vec.rt#L445-L451); [`rattle/library/std/specs/Allows.antt:719`](/rattle/library/std/specs/Allows.antt#L719) shows `string::FromUtf8Error::impl-PartialEq` forced to `fallible_allocations` because `FromUtf8Error` at [`rattle/library/std/src/string.rt:55-59`](/rattle/library/std/src/string.rt#L55-L59) derives `PartialEq` over `bytes: Vec<u8>`).
- **Define effect-combinator `abbrev`s in `rattle/library/alloc/specs/`:**
  - Add small effect-combinator `abbrev`s in [`rattle/library/alloc/specs/Vec.antt`](/rattle/library/alloc/specs/Vec.antt) (analogous to `specs.vec.zeroing` at [`Vec.antt:304-306`](/rattle/library/alloc/specs/Vec.antt#L304-L306), used by `Vec::try_zeroed` at [`rattle/library/alloc/src/vec/zeroed.rt:33,46`](/rattle/library/alloc/src/vec/zeroed.rt#L33)) and [`rattle/library/alloc/specs/Boxed.antt`](/rattle/library/alloc/specs/Boxed.antt) covering element comparison effects under `no_more` while excluding `A-Allocator-MayDo`:
    - `Vec::eq`: `T-PartialEq.{eq, eq_in_bulk, contains_in_bulk}-allows` (matching [`rattle/library/core/src/cmp.rt:122-155,391-410`](/rattle/library/core/src/cmp.rt#L122-L155)).
    - `Vec::partial_cmp`: `T-PartialOrd.{partial_cmp, partial_cmp_in_bulk}-allows` plus `T-PartialEq` effects (matching [`rattle/library/core/src/cmp.rt:161-214,412-429`](/rattle/library/core/src/cmp.rt#L161-L214)).
    - `Vec::cmp`: `T-Ord.{cmp, cmp_in_bulk}-allows` plus `PartialOrd`/`PartialEq` supertraits (matching [`rattle/library/core/src/cmp.rt:216-245,431-447`](/rattle/library/core/src/cmp.rt#L216-L245)).
    - `Box<T, A>`: direct `T-PartialEq.eq-allows`, `T-PartialOrd.partial_cmp-allows`, and `T-Ord.cmp-allows`.
- **Attach `limited_to` specs on `Vec<T, A>` and `Box<T, A>` comparisons:**
  - Attach `spec { λ run. limited_to (...) this-clauses run }` to `PartialEq::eq`, `PartialOrd::partial_cmp`, and `Ord::cmp` on `Vec<T, A>` ([`rattle/library/alloc/src/vec.rt:657-675`](/rattle/library/alloc/src/vec.rt#L657-L675)) and `Box<T, A>` ([`rattle/library/alloc/src/boxed.rt:309-327`](/rattle/library/alloc/src/boxed.rt#L309-L327)).
  - Keep their [`rattle/library/alloc/specs/Allows.antt:31-33,107-109`](/rattle/library/alloc/specs/Allows.antt#L31-L33) `no_more` entries so `narrowed_limit` forms `in_both own others` ([`rattle/compiler/proving/statements/src/functions/guarantees.rt:315-329`](/rattle/compiler/proving/statements/src/functions/guarantees.rt#L315-L329)) and [`rattle/compiler/proving/statements/src/functions/summarizing.rt:96-97`](/rattle/compiler/proving/statements/src/functions/summarizing.rt#L96-L97) keeps `keeps_defaults = true` under `#![total]`.
  - Coordinate with [`#144`](https://github.com/kixel-ai/rattle/issues/144): `Box<T, A>::{eq, partial_cmp, cmp}` call `&**self` ([`Box::deref`](/rattle/library/alloc/src/boxed.rt#L180-L185)), which `#144` narrows to `no_effects`. If `#144` has not landed yet, avoid calling `Box::deref` inside `Box<T, A>`'s comparison bodies (or rebase once `#144` lands) so `Box::deref`'s `A-Allocator-MayDo` does not block proving `Box<T, A>` comparisons.
- **Verify zero-hand-proof derived callers early (`allowances.rt` vs `grind_qf`):**
  - Unlike constant `no_effects` (`does_nothing == true` at [`rattle/compiler/proving/proof-terms/src/callees/bounds/allowances.rt:259`](/rattle/compiler/proving/proof-terms/src/callees/bounds/allowances.rt#L259)), effect-polymorphic `limited_to` falls through to `x.field(cause, "1")` (`allowances.rt:277-281`, reading `others` which still holds `A-Allocator-MayDo`) and emits a `DoesNoOther` `-effects` goal handled by `grind_qf` ([`rattle/compiler/proving/prover/src/generated/tactics.rt:15-22`](/rattle/compiler/proving/prover/src/generated/tactics.rt#L15-L22)).
  - Test multi-arm `#[derive(PartialEq, PartialOrd, Ord)]` (including `In(Vec<String>)` and `Box<String>`) and generic `fn eq_vecs<T: PartialEq>` with `default_tactic = auto` and zero hand proofs (mirroring [`rattle/tests/programs/allowing/fallible_collections/src/main.rt:74-81`](/rattle/tests/programs/allowing/fallible_collections/src/main.rt#L74-L81)). If `grind_qf` does not close any derived or generic `-effects` goal automatically, add a small targeted fast-path in [`rattle/compiler/proving/proof-terms/src/callees/bounds/allowances.rt:256-286`](/rattle/compiler/proving/proof-terms/src/callees/bounds/allowances.rt#L256-L286) reading `in_both`'s `.0` (`own`) while preserving full soundness.
- **Narrow `std`'s `FromUtf8Error::impl-PartialEq`:**
  - Change `("string::FromUtf8Error::impl-PartialEq", fallible_allocations)` to `no_more` in [`rattle/library/std/specs/Allows.antt:719`](/rattle/library/std/specs/Allows.antt#L719) ([`rattle/library/std/src/string.rt:55-59`](/rattle/library/std/src/string.rt#L55-L59)).
- **Verification & negative tests:**
  - Add positive tests under `rattle/tests/programs/allowing/` with `("", no_more)` + `default_tactic = auto` covering derived `PartialEq`/`PartialOrd`/`Ord` on nested enums/structs containing `Vec<String>` and `Box<String>` (mirroring `moq-dev/metrics#47`), generic `fn eq_vecs<T: PartialEq>`, and `Vec<u32, CustomAlloc>::eq` (soundly `no_more` because `eq` never calls `A`).
  - Add negative tests confirming that an allocating, panicking, or side-effecting element `PartialEq::eq` is refused under `no_more`, and that `Vec<T, Global>::drop` and `Box<T, Global>::drop` remain `fallible_allocations`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#148](https://github.com/kixel-ai/rattle/issues/148)

## Related

- [Expose try_clone, Box::try_new, and missing Allows.antt contracts for VecDeque, BTreeMap, BTreeSet, and Box](/quest/m1/fallible-bounded-collections-contracts.md) - sibling `m1` `Allows.antt` collection quest
- [Stabilize specs/Allows.antt parsing and lift limited_to placement and composition restrictions](/quest/m2/ergonomic-allows-and-limited-to.md) - unblocks `limited_to` on generic trait method `Hash::hash` (PR `#128`)
- [#144](https://github.com/kixel-ai/rattle/issues/144) - sibling `Box<T, A>` constant `no_effects` deref/borrow quest (tracked in PR `#151`)

## Hosts

- linux
- x86_64 - modifies `rattle/library/{alloc,std}` (and potentially `proof-terms`), rebuilds `rattle/build/rattle`, and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
