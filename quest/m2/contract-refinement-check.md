# [M] Check in the compiler that a new contract refines an old one

## Goal

Given two revisions of a crate, `rattle` says for each exported item whether the new contract can replace the old one for every caller: `Proved`, `Incompatible` or `Unknown`, as versioned JSON. Only AnTT's own check gives `Proved`, and anything the compiler can't decide is `Unknown`.

Non-goals: uniqueness or tightness (`--tight`, `--keep`), which stays out until a consumer needs it, since a good contract may allow several results; re-proving callers; and semver policy, which is `snek`'s.

## Plan

Decided 2026-12-31 (orchestrator, `/quest-import` `#207`): ✅ state refinement over elaborated contracts inside `statements` and `prover` (rejected: generating `.rt` wrappers from contract text, which breaks on generics, opaque types, ghosts and starred clauses; a Rust implication engine in `snek`, which is a second unverified semantics).

- **Assumptions first:** compare the two [closures](/quest/m2/contract-list-v2-closure.md). Different compiler, logic or standard-library stamps, targets or features give `Unknown`, as does `complete: false`. New axioms, foreign functions or `unproved` modules are reported as a wider trust surface and never give `Proved`.
- **Equal digests** give `Proved` with no AnTT check.
- **Otherwise** match items by path and compatible signature. A removed item or an incompatible signature is `Incompatible`. For the rest, check over [`Stated`](/rattle/logic/descriptions/src/Callable.antt), for all generics, lifetimes and arguments that meet the old `Requires`:
  - the new `Requires` holds;
  - the old `IsTotal` implies the new one;
  - [`DoesNoMore`](/rattle/logic/descriptions/src/Mode.antt) holds of the new `Allows` and the old, which covers panics, allowances and system calls;
  - the new `Ensures` implies the old one.
- **`Incompatible` needs evidence:** a structural break, or a counterexample that AnTT checked. A failed or cut-off proof is `Unknown`.
- **Changed clauses outside `Stated`** (`requires*`, `ensures*`, `io`, `always`, `canceled`, raw `spec`, `async`) and changed `Model` or `Owns` definitions are `Unknown` in this quest.
- **Two revisions in one project:** both define `Rattle.<crate>.*`, so they need distinct module roots. Settle this first, as the rest depends on it: prefer renaming roots as the interfaces are loaded, and don't let one revision's definitions stand in for the other's. Each item is checked alone, as `theorem/weak.rt` does, so one failure says nothing of the others.
- **Tests:** weaker and stronger `requires` and `ensures`, a dropped `total`, a widened allowance, a spec-only change under identical headers, each unsupported clause, mismatched stamps and a forced step limit. Check soundness a second way: for a generated family of small contracts over bounded integers, compare each `Proved` and `Incompatible` with brute-force enumeration.
- `rattle/compiler/cli/**` changes, so run the seeded 5-stage `./bootstrap.sh <seed>`, then the gate tier, with no new axioms.

## Required

- [Complete contract-list closure](/quest/m2/contract-list-v2-closure.md) - gives the digests, stamps and completeness this compares

## Closes

- [#207](https://github.com/kixel-ai/rattle/issues/207)

## Related

- [Structured --weak-contracts outcomes](/quest/m2/weak-contract-outcome-records.md) - sibling from the same issue
- [kixel-ai/snek#838](https://github.com/kixel-ai/snek/issues/838) - consumer, `snek audit --against`
- [kixel-ai/snek#839](https://github.com/kixel-ai/snek/issues/839) - consumer, `snek-semver`

## Hosts

- linux
- x86_64 - seeded 5-stage bootstrap and compiler proofs
