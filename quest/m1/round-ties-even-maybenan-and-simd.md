# [S] Add MaybeNan and StdFloat round_ties_even

## Goal

Add proved `MaybeNan<{f32,f64}>::round_ties_even` and `core::simd::StdFloat::round_ties_even`—wiring `"simd_round_ties_even"` to Rattle's existing `VectorOp::EachLane(UnaryOp::ToWhole(Mode::AnyNan, Rounding::TiesEven))` MIR op—with zero new MIR ops or axioms and a verified two-step bootstrap migration.

Non-goals: re-implementing already-existing scalar `f32`/`f64` `{floor, ceil, trunc, round, round_ties_even}`, `MaybeNan<{f32,f64}>` `{floor, ceil, trunc, round}`, or `StdFloat` `{floor, ceil, trunc, round}`; changing MIR, `rattle/logic/semantics`, `rattle/logic/floats`, the interpreter, or x86-64 codegen (all 5 `Rounding` modes including `TiesEven` already exist end-to-end); wiring `"simd_saturating_cast"` for `Simd::cast` float-to-int (separate follow-up if needed); or `core::hint::cold_path` (owned by sibling [`/quest/m1/core-cold-path-faithful-sentinel-and-simd-bits.md`](/quest/m1/core-cold-path-faithful-sentinel-and-simd-bits.md)).

## Plan

Decided 2026-12-29 (maintainer, `/quest-import` `#155`), updated 2026-12-30: ✅ split `#155` into this `[S]` `m1` quest (strictly the two missing `round_ties_even` methods, sequenced after PR `#35`) while `core::hint::cold_path` lives in consolidated [`/quest/m1/core-cold-path-faithful-sentinel-and-simd-bits.md`](/quest/m1/core-cold-path-faithful-sentinel-and-simd-bits.md) (rejected: keeping `#155` combined; implementing `StdFloat::round_ties_even` as a scalar `by_lane` loop forfeiting O3/`mir2llvm` vectorization; bundling `"simd_saturating_cast"` into this migration; closing `#155`).

- **Existing end-to-end foundation (zero MIR, logic, interpreter, or backend edits required):**
  - MIR, semantics, quoting, interpreter, and recheck already cover `Rounding::TiesEven` and `UnaryOp::ToWhole`: [`rattle/compiler/mir/src/operator.rt:26-48`](/rattle/compiler/mir/src/operator.rt#L26-L48), [`rattle/logic/semantics/language/src/Operators.antt:181`](/rattle/logic/semantics/language/src/Operators.antt#L181), [`rattle/compiler/proving/quote/src/operators.rt:34,53`](/rattle/compiler/proving/quote/src/operators.rt#L34-L55), [`rattle/compiler/interpreter/src/language/operators.rt:278,292`](/rattle/compiler/interpreter/src/language/operators.rt#L278-L292), and [`rattle/bootstrap/recheck/types/mir-types.antt:96,116`](/rattle/bootstrap/recheck/types/mir-types.antt#L96-L116).
  - Baseline, O3, and quick codegen already lower `ToWhole(_, Rounding::TiesEven)` on scalars and vectors: baseline ([`rattle/compiler/backend/codegen/baseline/src/number/float.rt:128,293`](/rattle/compiler/backend/codegen/baseline/src/number/float.rt#L128-L293), [`rattle/compiler/backend/codegen/baseline/src/vector/making.rt:91`](/rattle/compiler/backend/codegen/baseline/src/vector/making.rt#L91)), O3 ([`rattle/compiler/backend/codegen/optimizing/lowering/src/operator/float.rt:193,223`](/rattle/compiler/backend/codegen/optimizing/lowering/src/operator/float.rt#L193-L223), [`rattle/compiler/backend/codegen/optimizing/lowering/src/vector/floats.rt:54-62,160-163`](/rattle/compiler/backend/codegen/optimizing/lowering/src/vector/floats.rt#L54-L163)), and quick ([`rattle/compiler/backend/codegen/quick/src/scalars/floats.rt:245,310`](/rattle/compiler/backend/codegen/quick/src/scalars/floats.rt#L245-L310), [`rattle/compiler/backend/codegen/quick/src/lanes/floats.rt:85-91`](/rattle/compiler/backend/codegen/quick/src/lanes/floats.rt#L85-L91), [`rattle/compiler/backend/codegen/quick/src/lanes/slow.rt:373-383`](/rattle/compiler/backend/codegen/quick/src/lanes/slow.rt#L373-L383)).
  - Scalar `f32`/`f64` already prove and expose `round_ties_even` at [`rattle/library/core/src/num/floats.rt:75-123`](/rattle/library/core/src/num/floats.rt#L75-L123) (`105-113`), and `x.library("ties_even")` already exists for proof terms ([`rattle/compiler/proving/proof-terms/src/operators.rt:343-344`](/rattle/compiler/proving/proof-terms/src/operators.rt#L343-L344)).
- **Two-step bootstrap migration ([`rattle/bootstrap/README.md:20-40`](/rattle/bootstrap/README.md#L20-L40)):**
  - Even with zero MIR changes, calling a new intrinsic name `"simd_round_ties_even"` from `library/core` breaks pre-PR seed compilers in stage 1, so split the implementation across two commits:
  - **Commit 1 (bridge — compiler + reference only; compiles cleanly with a pre-PR seed):**
    - Wire `"simd_round_ties_even"` to `EachLane(UnaryOp::ToWhole(Mode::AnyNan, Rounding::TiesEven))` in [`rattle/compiler/lower/src/emitter/vectors.rt:83-92`](/rattle/compiler/lower/src/emitter/vectors.rt#L83-L92), [`rattle/compiler/lower/specs/Lang.antt:182-185`](/rattle/compiler/lower/specs/Lang.antt#L182-L185), [`rattle/compiler/lower/proofs/Answers/Emitter/Vectors.antt:27-221`](/rattle/compiler/lower/proofs/Answers/Emitter/Vectors.antt#L27-L221), [`rattle/compiler/proving/proof-terms/src/operators/vectors.rt:125-134`](/rattle/compiler/proving/proof-terms/src/operators/vectors.rt#L125-L134), and [`rattle/reference/src/Encoding/Vectors.antt:57-60`](/rattle/reference/src/Encoding/Vectors.antt#L57-L60) (note [`rattle/compiler/resolve/src/headers/intrinsic.rt:49-100`](/rattle/compiler/resolve/src/headers/intrinsic.rt#L49-L100) already accepts `simd_*` via its catch-all arm).
    - Note: if [`/quest/m1/merge-queue-workflows.md`](/quest/m1/merge-queue-workflows.md) is live on `main` when implementing, land Commit 1 on `main` first so the merge queue's `origin/main` seed knows `"simd_round_ties_even"`.
  - **Commit 2 (`library/core` + tests + migration docs):**
    - Add `MaybeNan<{f32,f64}>::round_ties_even` in [`rattle/library/core/src/num.rt:148-174`](/rattle/library/core/src/num.rt#L148-L174) calling existing `intrinsics::round_ties_even` (specs already re-export `ties_even` at [`rattle/library/core/specs/Numbers/F64/Plain.antt:17-18`](/rattle/library/core/specs/Numbers/F64/Plain.antt#L17-L18)).
    - Add `simd_round_ties_even` in [`rattle/library/core/src/intrinsics.rt:271-274`](/rattle/library/core/src/intrinsics.rt#L271-L274) and `round_ties_even` on `StdFloat`/`FloatLane` in [`rattle/library/core/src/simd/num.rt:148-158`](/rattle/library/core/src/simd/num.rt#L148-L158), [`rattle/library/core/src/simd/floats.rt:76-94`](/rattle/library/core/src/simd/floats.rt#L76-L94), and [`rattle/library/core/specs/Numbers/Simd.antt:183-222`](/rattle/library/core/specs/Numbers/Simd.antt#L183-L222) (`FloatLane` at `192-195` and `float` at `212-215`).
    - Extend [`rattle/tests/library/floats/whole.rt:12`](/rattle/tests/library/floats/whole.rt#L12) and [`rattle/tests/library/simd/floats.rt:129-133`](/rattle/tests/library/simd/floats.rt#L129-L133) covering ties-to-even (`±0.5`, `±1.5`, `±2.5`, `±0.0`, `±∞`, `NaN`, subnormals) for `MaybeNan<f32>`, `MaybeNan<f64>`, `Simd<f32, N>`, and `Simd<f64, N>`.
    - Document the exact pre-PR seed -> Commit 1 -> HEAD migration steps (preserving Commit 1's SHA) in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md).
- **Verification & bootstrap:**
  - Run a real pre-PR seed migration (`pre-PR seed -> Commit 1 -> HEAD`), confirm byte-identical stages 4 and 5 on `x86_64-linux`, and run `quest test --tier gate` (`reference-check`, `rattle-proofs`) plus `bazel test //tests/library/floats/... //tests/library/simd/...` with zero new axioms.

## Required

- [Add codec SIMD MIR ops and lower core::simd load_select/store_select to masked accesses](/quest/m1/codec-simd-mir-ops.md) - open PR `#35` edits `rattle/compiler/lower/src/emitter/vectors.rt`, `rattle/compiler/lower/proofs/Answers/Emitter/Vectors.antt`, `rattle/reference/src/Encoding/Vectors.antt`, and `rattle/bootstrap/README.md` with its own two-step bootstrap migration; land first to avoid duplicate migration rows and vector-table proof churn

## Closes

- [#155](https://github.com/kixel-ai/rattle/issues/155)

## Related

- [Core unblocks: cold_path #[cold], 32-bit faithful::next_one sentinel, and SimdFloat to_bits/from_bits](/quest/m1/core-cold-path-faithful-sentinel-and-simd-bits.md) - consolidated `m1` `library/core` quest owning `core::hint::cold_path` from `#155`
- [kixel-ai/snek#729](https://github.com/kixel-ai/snek/issues/729) - companion `mir2rs` SIMD `EachLane(Unary::ToWhole(..))` lowering (`mir2llvm` scalar+vector and `mir2rs` scalar already exist)

## Hosts

- linux
- x86_64 - verifies the two-step pre-PR seed bootstrap migration (stages 4 == 5) and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
