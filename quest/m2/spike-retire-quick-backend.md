# [S] Spike retiring codegen/quick and passes/quick-specialize

## Goal

Run a time-boxed measurement and feasibility spike on retiring `rattle/compiler/backend/codegen/quick` (~399k lines) and `rattle/compiler/backend/passes/quick-specialize` (~217k lines)—together ~616k lines (~26% of `rattle/compiler/backend/`'s 2.32M lines)—measuring their exact share of `//compiler:proved` and `//compiler:verdicts` wall time, disk footprint, and peak RSS, and verifying whether `bootstrap.sh` Stage 3 can transition via `baseline` or `mir2llvm` before committing to deletion.

Non-goals: deleting `codegen/quick` or `passes/quick-specialize` in this quest, touching `codegen/baseline`, `codegen/optimizing`, or `x86-model/`, or weakening verified x86-64 O3 verdicts.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ run a measurement spike first before deleting `codegen/quick` + `passes/quick-specialize` so the deletion decision is grounded in exact `//compiler:proved`/`//compiler:verdicts` RSS, wall-time, and Stage-3 bootstrap measurements (rejected: deleting `quick` directly without measuring Stage-3 impact; keeping all three verified x86-64 backends without measuring their cost).

- **Dependency & proof-cost audit ([`/rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel), [`/rattle/compiler/backend/codegen/`](/rattle/compiler/backend/codegen/), [`/rattle/compiler/backend/passes/quick-specialize/`](/rattle/compiler/backend/passes/quick-specialize/)):**
  - Use `bazel query` and Bazel build profiles on `//compiler:proved` and `//compiler:verdicts` to measure the exact target count, proof wall time, `bazel-bin` disk footprint, and peak RSS attributable to `codegen/quick` + `passes/quick-specialize` (plus `verdict` link/check overhead in `//compiler/cli/rattle`, currently `proof_megabytes = 21500`).
  - Inventory every caller and test that selects dev/quick codegen (`Level::Dev` / `quick_specialize`), including `rattle/bootstrap.sh` Stage 3 (`optimize build/stage2/rattle build/stage3`), `rattle build --incremental`, and `//tests/...`.
- **Throwaway feasibility variant:**
  - In a throwaway branch/worktree, route `Level::Dev` to `baseline` (keeping `optimizing` for `-O3` and noting that `snek`/`mir2llvm` handles fast multi-arch dev builds) and measure:
    1. `//compiler:proved` and `//compiler:verdicts` wall time, disk footprint, and `//compiler/cli/rattle` verdict `memory.peak`.
    2. `bootstrap.sh` Stage 3 → Stage 4 timing when Stage 3 uses `baseline` (or skips Stage 3 when starting from an existing O3 `build/rattle` / `mir2llvm` compiler).
    3. Any test suite regressions or MIR-op duplication savings across `#35` (codec SIMD), `#39` (crypto SIMD), and `#56` (relaxed atomics).
- **Deliverable:**
  - Report measured before/after numbers and recommend either (a) a follow-up deletion quest retiring `codegen/quick` + `passes/quick-specialize` (with exact Stage-3 bootstrap plan), (b) splitting `rattle-prover` (MIR-only) from `rattle-x86`, or (c) keeping `quick` if Stage-3/dev tradeoffs outweigh the savings.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - `//compiler/cli/rattle` verdict peak RSS is the tightest memory constraint
- [Export proved noalias, inbounds provenance, and pre-scalarized MIR for mir2llvm](/quest/m2/mir-export-opt-metadata.md) - LLVM-first fast dev/release codegen path in `rattle2`
- [Add codec SIMD MIR ops and lower core::simd load_select/store_select to masked accesses](/quest/m1/codec-simd-mir-ops.md) - example MIR op that currently touches all 3 x86-64 backends
- [Add portable AES, SHA-512, and zeroize_bytes MIR ops and core intrinsics](/quest/m1/crypto-simd-and-zeroize-mir-ops.md) - example MIR op touching all 3 x86-64 backends
- [Weaken Ordering::Relaxed to true relaxed semantics and add direct atomic RMWs](/quest/m2/relaxed-atomics-and-direct-rmw.md) - example MIR op touching all 3 x86-64 backends

## Hosts

- linux
- x86_64 - profiles `//compiler:proved`, `//compiler:verdicts`, and Stage-3 bootstrap timing

## Status

- Parked: static inventory is complete. The proof, RSS, disk, bootstrap, and MIR-duplication trials remain for a quiet x86_64 host.
- The baseline proof variant must remove quick-related packages from the measured closure rather than merely rerun the same proof graph. Prefer skipping Stage 3 and timing O3 from the baseline-built Stage 2. The source-root `compile` route is a secondary feasibility check.

## Waiting

- Maintainer (action): provide a quiet x86_64 host slot with enough cgroup memory for the two proof suites and seeded bootstrap variants. Verify that the host admits the gated jobs before rerunning this quest.
