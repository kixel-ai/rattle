# [S] Finish quick backend retirement spike

## Goal

Finish the missing measurements for retiring `rattle/compiler/backend/codegen/quick` and `rattle/compiler/backend/passes/quick-specialize`. Report alternating gated wall time, peak RSS, `bazel-bin` disk footprint, `//compiler/cli/rattle` verdict memory peak, Stage 3 to Stage 4 timing, and codec SIMD, crypto SIMD, and relaxed-atomic MIR-op duplication for the current tree and a valid baseline Stage 3 variant. Use the results to recommend deletion, a prover/x86 split, or retaining quick.

## Plan

Parked after the initial inventory in [`rattle/docs/quick-backend-spike.md`](/rattle/docs/quick-backend-spike.md). The next run must use `bazel query 'kind(rule, deps(...))'`, route Stage 3 through `compile build/stage2/rattle build/stage3 compiler/cli/rattle` or explicitly measure skipping Stage 3, and run at least five alternating gated trials with the same cache and resource setup.

## Hosts

- linux
- x86_64 - full proofs and bootstrap timing

## Waiting

- Maintainer (action): provide a quiet x86_64 host slot with enough cgroup memory for the two proof suites and two seeded bootstrap variants. Verify that the host admits the gated jobs before rerunning this quest.
