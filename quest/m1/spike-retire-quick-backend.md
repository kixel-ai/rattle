# [S] Spike retiring codegen/quick and passes/quick-specialize

## Goal

Run a time-boxed measurement and feasibility spike on retiring `rattle/compiler/backend/codegen/quick` (~399k lines) and `rattle/compiler/backend/passes/quick-specialize` (~217k lines)—together ~616k lines (~26% of `rattle/compiler/backend/`'s 2.32M lines)—measuring their exact share of `//compiler:proved` and `//compiler:verdicts` wall time, disk footprint, and peak RSS, and verifying whether `bootstrap.sh` Stage 3 can transition via `baseline` or `mir2llvm` before committing to deletion.

Non-goals: deleting `codegen/quick` or `passes/quick-specialize` in this quest, touching `codegen/baseline`, `codegen/optimizing`, or `x86-model/`, or weakening verified x86-64 O3 verdicts.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ run a measurement spike first before deleting `codegen/quick` + `passes/quick-specialize` so the deletion decision is grounded in exact `//compiler:proved`/`//compiler:verdicts` RSS, wall-time, and Stage-3 bootstrap measurements (rejected: deleting `quick` directly without measuring Stage-3 impact; keeping all three verified x86-64 backends without measuring their cost).
Decided 2027-01-01 (maintainer, `/quest-plan` 35h audit): ✅ promote this spike from `m2` to `m1` after PR `#83` closed unmeasured on Dec 30 and recent PRs (`#203` touching 11 `quick-specialize` files, `#29` breaking only on `quick-specialize/rules/lemmas/Open/Drafting.antt:402`, plus open bridge PRs `#208`/`#218`) showed ongoing triple-backend tax across active `m1` work; reuse PR `#83`'s inventory (3,280 files / 610,243 lines / 26.06% of backend, and `compile` Stage-3 baseline route) and focus on running the alternating five-trial measurements and recording the go/no-go decision (rejected: keeping the spike stranded in `m2` behind 27 `m1` quests).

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
- [Add codec SIMD MIR ops and lower core::simd load_select/store_select to masked accesses](https://github.com/kixel-ai/rattle/pull/35) - example MIR op that currently touches all 3 x86-64 backends
- [Add portable AES, SHA-512, and zeroize_bytes MIR ops and core intrinsics](/quest/m1/crypto-simd-and-zeroize-mir-ops.md) - example MIR op touching all 3 x86-64 backends
- [Weaken Ordering::Relaxed to true relaxed semantics and add direct atomic RMWs](/quest/m2/relaxed-atomics-and-direct-rmw.md) - example MIR op touching all 3 x86-64 backends

## Hosts

- linux
- x86_64 - profiles `//compiler:proved`, `//compiler:verdicts`, and Stage-3 bootstrap timing
