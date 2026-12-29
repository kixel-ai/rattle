# [S] Adopt PREFIX-default_tactic rulesets in repetitive compiler proofs/Answers crates

## Goal

Eliminate repetitive hand-written `= grind (usual, ...)` boilerplate across `rattle/compiler/*/proofs/Answers/` by adopting Rattle's longest-prefix `PREFIX-default_tactic` ruleset hook—already used 59 times in `library/{core,alloc,std}` and 3 times in `examples/zlib`, but 0 times across `rattle/compiler/`—without polluting crate-wide `default_tactic`, altering any `.rt` compiler source, or requiring a `rattle/build/rattle` rebuild.

Non-goals: editing compiler `.rt` sources (remember `hash_compiler()` in [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh) hashes only `.rt` files, so pure `.antt` proof edits need no bootstrap rebuild), modifying `rattle/compiler/proving/prover/src/generated/tactics.rt`, or adding heavy rulesets to crate-wide `default_tactic` (which slows `grind` on unrelated functions).

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ adopt scoped `PREFIX-default_tactic` rulesets across high-boilerplate compiler `proofs/Answers/` crates in a standalone zero-bootstrap `[S]` `m2` quest to shrink proof maintenance overhead and validate before/after proving performance on `//compiler:proved` (rejected: leaving repetitive per-goal `grind` boilerplate across compiler `Answers/` files; expanding crate-wide `default_tactic`).

- **Target crates & verified boilerplate hotspots:**
  - Start with the highest-boilerplate `Answers/` files verified on `main` (each repeating identical `= grind (usual, ...)` answers across a single module/impl prefix):
    - [`rattle/compiler/backend/link/proofs/Answers/Section.antt`](/rattle/compiler/backend/link/proofs/Answers/Section.antt#L1-L87) (16 identical `section-impl-Sizes-* = grind (usual, sizes_fields, widest_fields)` answers replaceable by `pub ruleset section-impl-Sizes-default_tactic = (usual, sizes_fields, widest_fields)` in `proofs/Lib.antt`).
    - `rattle/compiler/backend/object/proofs/Answers/{Rope,File,Listing}.antt` (31 repetitive `= grind (...)` answers).
    - `rattle/compiler/typeck/proofs/Answers/{Message,Context/Goals}.antt` (20 repetitive `= grind (...)` answers).
    - `rattle/compiler/borrowck/proofs/Answers/Walk.antt` (`walk-impl-Walk-part_of-* = grind (usual, elements)`).
    - `rattle/compiler/body/proofs/Answers/{Ranged/Scopes,Builder/Handles,Builder}.antt` (24 repetitive answers).
    - `rattle/compiler/lower/proofs/Answers/{Emitter/Places/LocatePart,Openings/Numbering,Statics}.antt` (21 repetitive answers).
    - `rattle/compiler/interpreter/proofs/Answers/Machine.antt`, `rattle/compiler/traits/proofs/Answers/Assumed.antt`, `rattle/compiler/types/proofs/Answers/{Inference/Unknowns,Inference,Handles}.antt`, and `rattle/compiler/proving/derivation/proofs/Answers/{Chooser/Joins,Names/Arms}.antt`.
- **Implementation rules (grounded in [`rattle/compiler/proving/prover/src/generated/tactics.rt`](/rattle/compiler/proving/prover/src/generated/tactics.rt#L20-L46)):**
  - Export each scoped `pub ruleset <prefix>-default_tactic = (...)` from the crate's `proofs/Lib.antt` (since `nearest_ruleset` resolves prefix rulesets in `Rattle.<krate>.crate.proofs`, and `Homes::redirect` does not redirect `Answers`).
  - Keep prefixes as narrow as practical (`module-impl-Type-default_tactic` or `module-fn-default_tactic`) so extra rulesets never slow unrelated functions in the same crate.
  - Delete now-redundant trivial `Answers/` entries (and empty `Answers/*.antt` files + their `proofs/Lib.antt` re-exports) while preserving any non-trivial `elim`/case-split/custom answers.
- **Verification & performance gate:**
  - Confirm zero `.rt` files are modified (no `rattle/build/rattle` rebuild needed).
  - Run `bazel test //compiler:proved //compiler:verdicts` on `x86_64-linux` with zero new axioms and record before/after line counts deleted plus wall-time / peak-RSS checks on the edited crates to confirm no `grind` regression.

## Related

- [Fix documentation and skill contradictions and document buried Rattle and AnTT features](/quest/m1/docs-and-skills-truthfulness-upgrade.md) - documents `PREFIX-default_tactic` in `rattle/docs/` and `skills/rattle/`
- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - complementary compiler proving efficiency work

## Hosts

- linux
- x86_64 - runs `bazel test //compiler:proved //compiler:verdicts` and measures proving wall-time/RSS parity
