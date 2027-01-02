# [M] Build native-Rattle antt-refiner-decls: declaration groups, derived eliminators, and match lowering

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-refiner-decls/` replacing the declaration-group and match-lowering half of [`antt-refiner`](/antt/crates/antt-refiner/Cargo.toml) (~29k non-test LOC): elaborating `def`, `abbrev`, `axiom`, `data` (indexed, `mutual`, higher inductive with path constructors), `record` (with η, `as`, `open`), derived eliminators & recursion principles, value-side pattern-match unification (`antt-refiner/src/matches/`), hole-recheck passes, and diagnostic re-runs that hand finished declarations to `rattle/compiler/antt-kernel` for admission.

Non-goals: tactic implementations (owned in parallel by [`/quest/m4/zero-rust/native-antt-tactics-rewriting.md`](/quest/m4/zero-rust/native-antt-tactics-rewriting.md), [`/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md`](/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md), and [`/quest/m4/zero-rust/native-antt-tactics-grind.md`](/quest/m4/zero-rust/native-antt-tactics-grind.md)), or project/session/cache orchestration.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit): ✅ keep declaration-group elaboration, derived eliminators, and value-side match compilation in a focused `[M]` crate cleanly separated from `antt-refiner-core` (applying the Wave-0 calibration rule to split derived-eliminator/HIT elaboration from match-value unification if projected native-Rattle size exceeds ~10k LOC; rejected: combining all of `antt-refiner` into one `[L]` quest).

- **1. Declaration groups & derived definitions (`decls.rt`, `data.rt`, `record.rt`, `derived.rt`):**
  - Elaborate mutual declaration groups, `def`/`abbrev`/`unfoldable`/`unfolding`/`axiom`, indexed and higher inductive `data` declarations (strict positivity check, path constructor boundary checks, derived eliminators & Kan helpers), and `record` declarations (constructor, projections, η-rules, record update).
  - Hand each finished declaration through `Looks` straight into `rattle/compiler/antt-kernel` for independent admission, returning structured `Made` rows (name table, holes, findings).
- **2. Value-side pattern-match unification & re-run diagnostics (`matches.rt`, `rerun.rt`):**
  - Connect `antt-matches`'s splitting trees to `antt-values` index unification (`IndexEquationNotSolved`, `ClauseNotConfirmed`, `BoundaryMismatch`), clause compilation into kernel eliminators, and clean-pass / diagnostic re-run modes (refusal wording & best-effort guess without admitting anything).
- **3. Differential conformance & verification:**
  - Differentially test declaration elaboration and admission on `antt-tree` declaration-group fixtures dumped from Rust `antt` (covering `def`, `data`, `record`, HITs, `antt/tools/statement-faults/`, and negative declaration/match fixtures), confirming 100% kernel acceptance parity with `rattle/compiler/antt-kernel`.
  - Prove `//compiler/antt-refiner-decls/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-matches: dependent pattern-match compiler](/quest/m4/zero-rust/native-antt-matches.md) - provides splitting trees and coverage/termination checks
- [Build native-Rattle antt-refiner-core: bidirectional typing, Miller unifier, and instance search](/quest/m4/zero-rust/native-antt-refiner-core.md) - provides bidirectional typing and unification (inheriting `native-antt-values`'s PR `#232` Phases 2–3 gate)

## Related

- [Build native-Rattle antt-elab-lowering: declaration lowering, records, and prelude relocation](/quest/m4/zero-rust/native-antt-elab-lowering.md) - lowers scoped surface modules into the `antt-tree` groups refined here

## Hosts

- linux
- x86_64 - proves `//compiler/antt-refiner-decls/...` and runs differential declaration/statement-fault tests
