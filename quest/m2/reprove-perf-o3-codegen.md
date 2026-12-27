# [M] Re-prove or drop parked origin/perf O3 codegen commits and delete branch

## Goal

Audit, re-prove (`//compiler:proved`, `//compiler:verdicts`, and the full `IsBuiltFrom` backend refinement theorem), and benchmark the 3 parked O3 codegen commits from `origin/perf` (`8b04957f9`, `83721eff5`, `df56cd363`), landing only the ones that prove cleanly and deliver verified compile-time gains, then delete the remote `origin/perf` branch once every commit on it is accounted for.

Non-goals: landing any unproved O3 backend edit or relaxing `IsBuiltFrom` / `//compiler:proved` guarantees.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ park `origin/perf`'s 3 O3 codegen commits behind dedicated backend refinement re-proving after `m1`'s proving/CLI/encoding speedups (rejected: merging unproved O3 passes; dropping `origin/perf` without evaluating its wins).

- **Evaluate and prove each commit independently:**
  - `8b04957f9`: `rattle/compiler/backend/codegen/optimizing/emit/src/encode.rt` — size x86 emission scratch for the 15-byte instruction bound.
  - `83721eff5`: `rattle/compiler/backend/codegen/optimizing/passes/simplify/src/walk/memory/stores.rt` — reuse bounded adjacent-word counts in `simplify`.
  - `df56cd363`: `rattle/compiler/backend/codegen/optimizing/passes/alloc/src/assign.rt`, `expand/src/switch/radial.rt`, `expand/specs/RawThreshold.antt`, `expand/src/switch.rt`, and `tests/shifted_threshold_bank` — spill-slot and large-switch O3 compile speedups.
- **Verification & gating:**
  - Author all missing `.antt` refinement proofs so `bazel test //compiler:proved //compiler:verdicts` passes with zero new axioms or unproved modules.
  - Run O3 differential parity tests against the MIR interpreter (including `shifted_threshold_bank` if `df56cd363` is kept) and verify byte-identical stages 4 and 5 in `./bootstrap.sh build/rattle`.
  - If any commit's proof complexity exceeds its real compile-time benefit, explicitly drop it and record the rationale in PR `## Decisions`.
- **Branch cleanup:**
  - Once every commit on `origin/perf` has been either landed (via `m1` or this PR) or explicitly documented as dropped, delete the stale `origin/perf` branch so no unverified fork commits remain dangling.

## Required

- [Selectively land and re-prove `origin/perf` prover, driver, CLI, and bootstrap speedups](/quest/m1/prover-and-cli-perf.md)
- [Selectively land and re-prove `origin/perf` encoding, layout, and interpreter speedups](/quest/m1/encoding-and-interpreter-perf.md)

## Hosts

- linux
- x86_64 - O3 backend refinement proofs and self-hosting bootstrap require x86-64 Linux
