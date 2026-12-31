# [S] Disambiguate standalone Brand picks for multi-instance generic traits and update stale docs

## Goal

Prevent standalone `core::marker::Brand` picks in [`rattle/compiler/proving/proof-terms/src/callees/ghosts.rt`](/rattle/compiler/proving/proof-terms/src/callees/ghosts.rt) from emitting duplicate AnTT declarations when one function instantiates a generic ghost-only trait at multiple type arguments (both across calls and within one call), update the stale doc comments in [`rattle/compiler/proving/proof-terms/src/callees/calls/picks.rt`](/rattle/compiler/proving/proof-terms/src/callees/calls/picks.rt) and [`rattle/compiler/pool/src/snapshot.rt`](/rattle/compiler/pool/src/snapshot.rt), and add positive, reuse, stability, and negative tests.

Non-goals: inventing canonical Rust-type-argument mangling in author-written `Invariants.antt` identifiers (Rattle uses deterministic `-2`/`-3` ordinals everywhere in `proof-terms`/`statements`), parameterizing `pool::Snapshot`/`Now` by type arguments ([`/quest/m2/relax-brand-pick-apart-and-per-call-picks.md`](/quest/m2/relax-brand-pick-apart-and-per-call-picks.md) explicitly keeps them unparameterized due to `Ends`-dependent generic `T-decode`), or folding this work back into PR `#112`.

## Plan

Decided 2026-12-29 (triage, `/quest-import` `#157`): ✅ plan as an `[S]` `m2` follow-up (`## Required` on PR `#112`) using Rattle's existing deterministic `-2`/`-3` ordinal disambiguation matching `add_given` ([`rattle/compiler/proving/proof-terms/src/callees/ghosts.rt:341-351`](/rattle/compiler/proving/proof-terms/src/callees/ghosts.rt#L341-L351) on `main`, `348-356` on PR `#112`), `unused_goal_name` ([`rattle/compiler/proving/proof-terms/src/certificate/known.rt:653-660`](/rattle/compiler/proving/proof-terms/src/certificate/known.rt#L653-L660)), and `Scope::unused_name` ([`rattle/compiler/proving/statements/src/scope.rt:554-561`](/rattle/compiler/proving/statements/src/scope.rt#L554-L561)), plus both doc updates in one bootstrap cycle (alternatives: folding into PR `#112` rejected as already in final bootstrap; type-argument mangling rejected as inconsistent with `f-given` and fragile on generic/lifetime types; blanket `self.unsupported` refusal rejected as needlessly rejecting sound `ab::<Brand, Brand>()` calls).

- **Disambiguate standalone `Brand` picks in `choose_members` ([`rattle/compiler/proving/proof-terms/src/callees/ghosts.rt`](/rattle/compiler/proving/proof-terms/src/callees/ghosts.rt), lines `449-505` after PR `#112`):**
  - First check reuse against existing `Brand` `Choice`s by logical base/site key (`Brand-Trait` / `CALL-Brand-Trait`) AND `self.is_same_type(&choice.subject, witness)`—NOT only `choice.binder.name == word`—so a 3rd call instantiating the 2nd type argument (`Key<u16>`) reuses `Brand-Key-2` instead of minting `Brand-Key-3`.
  - When no existing choice matches `witness`, disambiguate `name` deterministically against names already used in **either** standalone declarations (`self.has_declared(...)` / `self.declarations`) **or** `f-given` fields (`self.asked.givens`, matching `add_given`)—producing `name`, `name-2`, `name-3`, ...—so mixing `f-given` fields and standalone `f-Brand-Trait` declarations never ignores a standalone pick or double-suffixes (`Brand-Key-2-2`), and so `declare_given_apart` ([`rattle/compiler/proving/proof-terms/src/flow/loops/in_debt.rt:51-80`](/rattle/compiler/proving/proof-terms/src/flow/loops/in_debt.rt#L51-L80)) / `declare` ([`rattle/compiler/proving/proof-terms/src/builder/declarations.rt:38-86`](/rattle/compiler/proving/proof-terms/src/builder/declarations.rt#L38-L86)) and `add_goal` ([`rattle/compiler/proving/proof-terms/src/certificate/known.rt:633-650`](/rattle/compiler/proving/proof-terms/src/certificate/known.rt#L633-L650)) never emit duplicate AnTT declarations (`already taken, by a record` / `ambiguous (2 declarations)`).
  - Check `self.is_picked_apart(&unique_name)`: if declared (e.g. `both-Brand-Key` + `both-Brand-Key-2`), emit `pick_apart(&unique_name, ty)`; if omitted, fall cleanly into `add_pick(&unique_name, ty)` so omitting the second standalone pick produces a clear missing-field diagnostic in `f-given` rather than `error: compiler bug`.
- **Update the two stale doc comments:**
  - [`rattle/compiler/proving/proof-terms/src/callees/calls/picks.rt:4`](/rattle/compiler/proving/proof-terms/src/callees/calls/picks.rt#L4): update the module doc comment to note that `picks.rt` serves both call ghosts and `Brand` trait members.
  - [`rattle/compiler/pool/src/snapshot.rt:15-16`](/rattle/compiler/pool/src/snapshot.rt#L15-L16): state accurately that a standalone `Brand` pick can read generic arguments when settled (`Ends`-independent), whereas `Snapshot` exposes undecoded `Models` without a type parameter because generic `T-decode` can depend on `Ends`.
- **Tests:**
  - Add tests under [`rattle/compiler/proving/proof-terms/tests/examples/ghosts/`](/rattle/compiler/proving/proof-terms/tests/examples/ghosts/) (and `refused/`):
    1. `Key<u8>` + `Key<u16>` across two calls (`a::<Brand>()`, `b::<Brand>()`) with standalone `both-Brand-Key` and `both-Brand-Key-2`.
    2. Single call passing both instances (`ab::<Brand, Brand>()`).
    3. Repeated call reusing `Brand-Key-2` for `Key<u16>` (stability / no `Brand-Key-3`).
    4. Mixed forms in one function: `Brand-Key` in `f-given` paired with a standalone `f-Brand-Key-2` declaration (and a 3rd distinct instance naming `Brand-Key-3`, not `Brand-Key-2-2`).
    5. Omitting `both-Brand-Key-2` failing cleanly without `compiler bug`.
- **Verification & bootstrap:**
  - Prove updated [`rattle/compiler/proving/proof-terms/proofs/Answers/Callees/Ghosts.antt`](/rattle/compiler/proving/proof-terms/proofs/Answers/Callees/Ghosts.antt) (and [`Invariants/Callees/Ghosts.antt`](/rattle/compiler/proving/proof-terms/proofs/Invariants/Callees/Ghosts.antt)) obligations.
  - Run seeded `./bootstrap.sh` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test --tier gate` (`rattle-proofs`) plus `bazel test //compiler/proving/proof-terms/tests/...` with zero new axioms.

## Required

- [Relax core::marker::Brand to support generic/lifetime args and per-call-site picks](/quest/m2/relax-brand-pick-apart-and-per-call-picks.md) - open PR `#112` introduces standalone `f-Brand-Trait` and per-call `f-CALL-Brand-Trait` picks that this quest disambiguates

## Closes

- [#157](https://github.com/kixel-ai/rattle/issues/157)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` (stages 4 == 5) and proves `library/core..std`, `//compiler:proved`, `//compiler:verdicts`, and `proof-terms/tests/...`
