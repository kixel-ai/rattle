# [M] Retire codegen/quick and passes/quick-specialize (~610k lines)

## Goal

Delete `rattle/compiler/backend/codegen/quick` and `rattle/compiler/backend/passes/quick-specialize` (~3,280 files, ~610,243 lines, 26.1% of `rattle/compiler/backend/`, and 1,465 Bazel rules per PR `#83`'s inventory), route `Level::Dev` to `codegen/baseline` (leaving `rattle2`'s `mir2llvm` to own fast multi-arch dev builds and keeping `codegen/baseline` + `codegen/optimizing` intact for self-hosting and verified x86-64 O3), eliminate triple-backend MIR-op duplication, and reduce `//compiler:proved`, `//compiler:verdicts`, and `//compiler/cli/rattle` verdict memory footprint.

Non-goals: touching `codegen/baseline`, `codegen/optimizing`, or `x86-model/`, weakening verified x86-64 O3 verdicts or `stage4 == stage5` reproducibility, or executing deletion before [`/quest/m1/spike-retire-quick-backend.md`](/quest/m1/spike-retire-quick-backend.md)'s Stage-3 bootstrap and RSS measurements confirm the transition path.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`), with its prerequisite spike promoted to `m1` 2027-01-01: ✅ plan concrete deletion of `codegen/quick` + `passes/quick-specialize` in `m2`, gated via `## Required` on [`/quest/m1/spike-retire-quick-backend.md`](/quest/m1/spike-retire-quick-backend.md) and **strictly conditional on the spike recommending option (a) (deletion)** under concrete Stage-3/RSS thresholds below — if the spike recommends (b) splitting the prover or (c) keeping `quick`, close/drop this quest via `quest rm` instead of deleting `quick` (rejected: leaving `quick` unscheduled after the spike; deleting unconditionally regardless of the spike's recommendation).

- **Go / no-go gate (from [`/quest/m1/spike-retire-quick-backend.md`](/quest/m1/spike-retire-quick-backend.md)'s measurement report):**
  - Proceed with deletion only if the `m1` spike's measurement report recommends option (a) and confirms that: (1) seeded `bootstrap.sh` Stage-3 + Stage-4 wall time stays within `+20%` of baseline (or net full-gate `bootstrap + //compiler:proved + //compiler:verdicts` wall time improves), (2) `//compiler/cli/rattle` verdict peak RSS drops meaningfully below the 27 GiB cgroup ceiling, and (3) no critical test/dev workflow requires `quick`. Otherwise abort before editing code and retire this quest with `quest rm`.

- **Route `Level::Dev` to `baseline` and remove `quick` dispatch (`rattle/compiler/backend/{build,codegen,passes}/`, `rattle/compiler/cli/`):**
  - Remove `codegen/quick` and `passes/quick-specialize` dependencies from `rattle/compiler/backend/codegen`, `rattle/compiler/backend/build`, and `rattle/compiler/cli/{rattle,verified,bootstrap}`.
  - Route non-O3 `Level::Dev` builds cleanly to `codegen/baseline` (removing `quick`-only fuel/specializer knobs or diagnosing removed CLI flags cleanly per fail-closed CLI rules), and remove `RattleSpecializer` from [`rattle/compiler/BUILD.bazel:59`](/rattle/compiler/BUILD.bazel#L59) plus all `codegen/quick` and `passes/quick-specialize` entries from `//compiler:proved`, `//compiler:runs`, and `//compiler:verdicts`.
  - Delete `rattle/compiler/backend/codegen/quick/` and `rattle/compiler/backend/passes/quick-specialize/` completely (including any `third_party/compiler-builtins/compiler/backend/codegen/quick/` mirrors).
- **Update bootstrap Stage 3 & docs ([`rattle/bootstrap.sh`](/rattle/bootstrap.sh), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh), [`rattle/compiler/backend/README.md`](/rattle/compiler/backend/README.md)):**
  - Apply the Stage-3 transition validated by [`/quest/m1/spike-retire-quick-backend.md`](/quest/m1/spike-retire-quick-backend.md) (running Stage 3 with `baseline` or direct seeded O3 transition where validated), while preserving full from-scratch stage-1 → stage-5 and byte-identical `stage4 == stage5` verification.
  - Update [`rattle/compiler/backend/README.md`](/rattle/compiler/backend/README.md), [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md), and [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) to document the two-backend (`baseline` + `optimizing`) architecture.
- **Verification & bootstrap:**
  - Measure and record before/after `//compiler:proved` wall time, `//compiler/cli/rattle` verdict peak RSS (`proof_megabytes`), `bazel-bin` footprint, and Stage-3 → Stage-5 bootstrap time.
  - Verify pre-PR seed compatibility (or document the migration step in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md)), confirm byte-identical stages 4 and 5 on `x86_64-linux`, and run `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) plus `//compiler:runs` and `//tests/...` with zero new axioms.

## Required

- [Spike retiring codegen/quick and passes/quick-specialize](/quest/m1/spike-retire-quick-backend.md) - records exact Stage-3 bootstrap and RSS/wall-time measurements validating the `baseline` Stage-3 transition

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - `//compiler/cli/rattle` verdict RSS is the tightest cgroup constraint
- [Add codec SIMD MIR ops and lower core::simd load_select/store_select to masked accesses](https://github.com/kixel-ai/rattle/pull/35) - benefits from removing triple-backend MIR-op duplication
- [Add portable AES, SHA-512, and zeroize_bytes MIR ops and core intrinsics](/quest/m1/crypto-simd-and-zeroize-mir-ops.md) - benefits from removing triple-backend MIR-op duplication
- [Weaken Ordering::Relaxed to true relaxed semantics and give fences real semantics](/quest/m2/relaxed-atomics-and-direct-rmw.md) - benefits from removing triple-backend MIR-op duplication

## Hosts

- linux
- x86_64 - deletes `quick`, rebuilds `rattle/build/rattle` (stages 4 == 5), and re-proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
