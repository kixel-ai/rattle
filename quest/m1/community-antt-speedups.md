# [M] Port verified community AnTT speedups (judge leaf-set, appendvec tiers, SCC mutual blocks)

## Goal

Port and benchmark three self-contained, Apache-2.0 community AnTT speedups that are absent from `origin/perf`—[`anthropics/rattle#105`](https://github.com/anthropics/rattle/pull/105) (`antt/judge` fast leaf-set comparison for reordered conjunctions/disjunctions), [`anthropics/rattle#98`](https://github.com/anthropics/rattle/pull/98) (`antt-appendvec` precomputed index tier boundaries), and `openrattleorg#488` (SCC-split mutual blocks + parallel built-in prelude loading at `-j >= 2` in `antt-elab`)—with zero soundness regressions, preserved `overflow-checks = true`, and matched before/after benchmarks on `x86_64-linux` and `aarch64-linux`.

Non-goals: relaxing AnTT kernel/step limits, duplicating profiler-driven optimizations in [`/quest/m1/antt-proving-hotspots.md`](/quest/m1/antt-proving-hotspots.md), or modifying Rattle compiler MIR/codegen passes.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ land these three community AnTT patches as an independent parallel `m1` quest so they do not collide with active PR `#19` (rejected: waiting for `m2`; leaving entirely to PR `#19`'s profiler).

- **Kernel fast leaf-set cofibration equivalence (`antt/kernels/judge/`):**
  - Port [`anthropics/rattle#105`](https://github.com/anthropics/rattle/pull/105) (also adopted by `openrattleorg/rattle#249` and `rattle-foundation/rattle`): when comparing conjunctions or disjunctions with the same top-level connective, compare exact sets of leaves under a bounded per-item worklist allowance (4,096 visits), falling back cleanly to the existing two-implication checker and step meter on a miss or exhausted allowance.
  - Verify `antt-judge` unit tests and dual-kernel (`--kernel both`) parity across reordered multi-factor proofs and negative rejection fixtures.
- **`antt-appendvec` tier lookup (`antt/crates/antt-appendvec/`):**
  - Port [`anthropics/rattle#98`](https://github.com/anthropics/rattle/pull/98): precompute index tier boundaries so hot `AppendVec` indexing avoids recomputing tier offsets per access.
- **Elaborator SCC mutual blocks & parallel built-in load (`antt/crates/antt-elab/`):**
  - Inspect and port `openrattleorg/rattle#488` (splitting mutual declaration blocks by strongly connected call components in `antt-elab`) and parallel built-in module loading when `-j >= 2`. Confirm identical verdicts, elaborated types, and axiom lists across `antt/lib`, `antt/port/seplogic`, and `rattle/logic` (allowing the expected per-SCC symbol/interface grouping change for separable `mutual` blocks), and update [`antt/docs/elaborator/s4-bidirectional-rules.md`](/antt/docs/elaborator/s4-bidirectional-rules.md) (`R4.12.12`) and [`antt/docs/packaging.md`](/antt/docs/packaging.md#L474) to match the SCC grouping rule.
  - Also evaluate [`anthropics/rattle#61`](https://github.com/anthropics/rattle/pull/61) / [`anthropics/rattle#52`](https://github.com/anthropics/rattle/pull/52) (skipping redundant dependency walks for prebuilt crates) if it stays clean and decoupled from `m1` PR `#21`; otherwise note as a follow-up.
- **Provenance & verification:**
  - Record full Apache-2.0 provenance (source repo, PR/commit SHA, original author, local changes) in commit messages.
  - Capture paired before/after wall-clock and peak-RSS measurements on `antt check` (`antt/lib`, `antt/port/seplogic`, `rattle/logic`) and `rattle/library/{core,alloc,std}`, confirming no regression on single-threaded or warm-cache runs.
  - Run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`), rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), and confirm `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Related

- [Profile AnTT proving bottlenecks and land top cache/elaborator speedups](/quest/m1/antt-proving-hotspots.md) - sibling `m1` AnTT performance work (active PR `#19`); coordinate or rebase cleanly if both touch `antt-elab`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and runs `//compiler:proved` and `//compiler:verdicts`
- aarch64 - verifies `bootstrap-static` and ARM64 AnTT parity/benchmarks
