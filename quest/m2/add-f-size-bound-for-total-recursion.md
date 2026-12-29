# [M] Add f-size-bound for total recursion and multi-parameter TYPE-size-settled lookup

## Goal

Close the total-recursion expressiveness gap flagged in [`rattle/compiler/proving/derivation/README.md`](/rattle/compiler/proving/derivation/README.md#L55) (*"A recursion's size has no such bound yet"*) by adding an optional `Ends`-independent `f-size-bound` hook (mirroring `f-loop-i-bound`) so `#[total]` functions can recurse on generic trait metrics (`#[total] fn run<S: Steps>(s: &mut S)`) whose size depends on `Ends`—and upgrade `settled_by_type` in [`rattle/compiler/proving/goals/src/sizes.rt`](/rattle/compiler/proving/goals/src/sizes.rt#L67) to scan all parameters for `TYPE-size-settled` rather than only the first parameter.

Non-goals: removing `is_settled` / `X-size-settled` (existing recursive proofs must continue working unchanged), changing loop measure syntax (`f-loop-i-bound`), or adding axioms to `rattle/logic/`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ implement `f-size-bound` in `stated_logic` + `goals`/`proof-terms` alongside multi-parameter `TYPE-size-settled` lookup in `m2`, accepting the `rattle/build/rattle` bootstrap rebuild because `f-size-bound` unblocks a class of currently impossible `#[total]` generic recursive functions while preserving 100% compatibility with existing `is_settled` proofs (rejected: deferring all `stated_logic`-touching quests; doing only the `goals/src/sizes.rt` lookup fix without `f-size-bound`).

- **Generalize `Size` and cycle-linking proofs in `stated_logic`:**
  - Generalize `record Size` in [`rattle/logic/descriptions/src/Function.antt`](/rattle/logic/descriptions/src/Function.antt#L255-L258) and its cycle-induction consumers in [`rattle/logic/descriptions/src/Linking/Goals.antt`](/rattle/logic/descriptions/src/Linking/Goals.antt#L47-L88) (plus downstream `logic/statements`, `logic/typing`, `logic/glue`) so a recursive function's `Size` can supply either:
    1. Existing `is_settled : (g) (π) (m) → of g no_ends m ≡ of g π m` (preserved with zero churn for all existing crates), OR
    2. An `Ends`-independent upper bound `bound : f.Generics → Model → ℕ` (reading only generics/ghosts or plain `no_ends` terms) together with an entry proof `is_bounded : IsTotal → of g π m ≤ bound g m` (so cycle induction picks initial `B.size = bound g m` before `π` exists, and recursive calls prove `of g' π' m' < of g π m ≤ B.size ⇒ of g' π' m' < B.size` at the live `π`).
  - Keep zero new axioms across all modified `rattle/logic/` libraries.
- **Wire `f-size-bound` and multi-parameter `TYPE-size-settled` in `goals` and `proof-terms`:**
  - In [`rattle/compiler/proving/goals/src/sizes.rt`](/rattle/compiler/proving/goals/src/sizes.rt#L21-L151):
    - Recognize standalone `f-size-bound {𝓁} : f-size-bound-given {𝓁}` in `proofs/Invariants.antt` (matching `f-loop-i-bound` in [`rattle/compiler/proving/proof-terms/src/flow/loops/ending.rt`](/rattle/compiler/proving/proof-terms/src/flow/loops/ending.rt#L14-L48)) and emit the `f-size-bounded` proof goal (`IsTotal → size ≤ bound`) instead of requiring `f-size-settled`.
    - Upgrade `settled_by_type` (`sizes.rt:67`) so when `f-size-settled` is absent and no `f-size-bound` is declared, it scans **all** parameters (peeling `&`/`&mut`/`&pin mut`) for a matching `TYPE-size-settled` / `krate-TYPE-size-settled` lemma rather than inspecting only the first parameter.
  - Thread the bounded `Size` variant through `rattle/compiler/proving/proof-terms/src/callees/recursion.rt` and `rattle/compiler/proving/prover/`.
- **Tests, docs & bootstrap verification:**
  - Add positive proof tests in `rattle/compiler/proving/proof-terms/tests/examples/recursion/` covering:
    1. A `#[total]` generic recursive function `fn run<S: Steps>(s: &mut S, ghost fuel: { ℕ })` whose `S-Steps.left` metric depends on `Ends` (previously unprovable), proved cleanly via `f-size-bound`.
    2. Mutually recursive `#[total]` functions using `f-size-bound`.
    3. Recursion on a second/third parameter typed by a generic recursive type (`Chain<T>` / `Tree<T>`) proving automatically via multi-parameter `TYPE-size-settled` without writing a redundant `f-size-settled`.
  - Add a negative proof test confirming that an invalid `f-size-bound` (where `size ≤ bound` fails at entry, or where the bound tries to depend on `Ends`) is refused.
  - Update [`rattle/compiler/proving/derivation/README.md`](/rattle/compiler/proving/derivation/README.md#L55) and `rattle/docs/REFERENCE.md`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`, and documenting bootstrap migration steps in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if `library/core` uses new logic hooks) and run `quest test` (`reference-check`, `rattle-proofs`) confirming `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Related

- [Fix documentation and skill contradictions and document buried Rattle and AnTT features](/quest/m1/docs-and-skills-truthfulness-upgrade.md) - documents `X-size-settled` and `f-loop-i-bound`
- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - sibling `m2` prover ergonomics and generic-proof work

## Hosts

- linux
- x86_64 - modifies `stated_logic`, rebuilds `rattle/build/rattle` (stages 4 == 5), and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
