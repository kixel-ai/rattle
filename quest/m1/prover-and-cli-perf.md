# [M] Selectively land and re-prove origin/perf prover, driver, CLI, and bootstrap speedups

## Goal

Cherry-pick, fully re-prove (`//compiler:proved` and `//compiler:verdicts`), and benchmark the 5 high-ROI proving, driver, CLI, and bootstrap speedups from `origin/perf` (`278ffd777`, `378cb575c`, `98363bb5c`, `9dcb0c02f`, `86117c099`), keeping every landed commit proven with zero new axioms or unproved modules.

Non-goals: merging `origin/perf`'s encoding/interpreter commits (owned by [`/quest/m1/encoding-and-interpreter-perf.md`](/quest/m1/encoding-and-interpreter-perf.md)) or its 3 unproved O3 codegen commits (`8b04957f9`, `83721eff5`, `df56cd363`, explicitly dropped under our LLVM-first short-term strategy). Once both this quest and `encoding-and-interpreter-perf.md` land, delete the stale `origin/perf` branch.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ selectively triage `origin/perf` into proven proving/CLI wins first, and drop the 3 unproved O3 codegen commits under our LLVM-first short-term backend strategy (supersedes earlier `m2` hold; rejected: keeping `reprove-perf-o3-codegen.md`; merging all 14 commits unverified).

- **Scope (5 commits from `origin/perf`):**
  - `278ffd777`: `rattle/compiler/proving/proof-terms/src/ownership/patterns/splits/variants.rt` — faster wide pattern replay and lower peak RSS.
  - `378cb575c`: `rattle/compiler/proving/prover/src/theorem/authored.rt` — find authored markers by literal suffix.
  - `98363bb5c`: `rattle/compiler/driver/src/modules.rt` — avoid rescanning module certainty during `Session::load`.
  - `9dcb0c02f`: `rattle/compiler/cli/rattle/src/build/crates.rt` — plan crates through resolved dependency positions.
  - `86117c099`: `rattle/bootstrap/steps.sh` — speed up O3 job planning.
- **Verification & gating:**
  - Review each commit for soundness/determinism and write or update any required `.antt` proofs (none of these 5 commits on `origin/perf` updated `.antt` files).
  - Run `bazel test //compiler:proved //compiler:verdicts` plus affected crate tests (`driver`, `proof-terms`, `prover`, `cli`) with zero new axioms or unproved modules.
  - Measure proving wall-clock time and peak RSS on `library/core..std` and wide-pattern proof cases before vs after; drop any individual commit whose speedup is unverified or introduces nondeterminism, and record why in the PR.
  - Confirm `rattle/bootstrap/export-compiler-mir.sh` remains deterministic across checkouts.

## Related

- [Selectively land and re-prove `origin/perf` encoding, layout, and interpreter speedups](/quest/m1/encoding-and-interpreter-perf.md) - sibling `origin/perf` triage quest; delete `origin/perf` once both quests land

## Hosts

- linux
- x86_64 - re-proving compiler crates and running Bazel verdicts require x86-64 Linux
