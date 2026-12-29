# [M] Generalize RattleFloats.Tracking to binary32 (f32)

## Goal

Extend Rattle's symbolic floating-point error-cancellation and double-double verifier (`RattleFloats.Tracking`, `RattleFloats.Code`, `RattleFloats.Tracked`, and `RattleFloats.Proofs.{ErrorFree,Tracking,Using}`) from `binary64`-only (`f64`) to parameterize over `(f : Format)` supporting both `binary32` (`f32`) and `binary64` (`f64`)—unblocking native `f32` precision/error-bound proofs for DSP/codec kernels (`kodecs`), rendering (`ray_tracer`), and future `f32::*_nearest` elementary math proofs while preserving backward-compatible `binary64` wrappers so existing `//library/core` proofs require zero churn.

Non-goals: adding the 17 missing `f32::*_nearest` elementary math methods to `library/core` in this PR (tracked as a dedicated follow-up issue once `binary32` tracking lands), vectorizing `Simd<f64, N>` `Elementary`, or adding new axioms to `RattleFloats`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ generalize `RattleFloats.Tracking` to `binary32` (`f32`) in `m4` while keeping the 17 missing `f32::*_nearest` stdlib methods as a separate follow-up issue so the `stated_logic` change stays tightly scoped at `[M]` (rejected: bundling all 17 `f32::*_nearest` implementations/proofs into one `[XL]` PR; deferring `binary32` tracking indefinitely).

- **Parameterize the 6 `binary64`-hardcoded `RattleFloats` modules over `(f : Format)`:**
  - Lower layers (`RattleIeee.Float`, `Ieee.antt`, `Grid.antt`, `Value.antt`, `Rounds.antt`, `Report.antt`, `Proofs/{Weights,Polys,FloatOps,ExactSteps,Results,Rounding,Scaling,Held,Exact}.antt`) are already parameterized over `Format`. Generalize the remaining 6 files in `rattle/logic/floats/src/`:
    1. [`rattle/logic/floats/src/Proofs/ErrorFree.antt`](/rattle/logic/floats/src/Proofs/ErrorFree.antt#L28-L67): parameterize `Good`, `canonicalize-fits`, `Held-val`, `Held-two^` (`low f`: 149 for `binary32` vs 1074 for `binary64`), `in_range` (`2^124` vs `2^1020`), `big` (`2^104`/`2^110` vs `2^1000`), `added`, `fast_sum_*`, `two_sum_exact`, `product_exact` (`2^-101` = `low - 2*prec` vs `2^-968`), `twice_exact`, and `scale_near` (`underflow_error f`: `2^-150` vs `2^-1075`).
    2. [`rattle/logic/floats/src/Tracking.antt`](/rattle/logic/floats/src/Tracking.antt#L210-L317): parameterize `zero_float`, `result` (`F.{add,sub,mul,mul_add,div} f`), `unit`/`tiny`/`big`, and `allows (literal x)` (`fits f x`) over `(f : Format)`.
    3. [`rattle/logic/floats/src/Code.antt`](/rattle/logic/floats/src/Code.antt#L33): parameterize `lit` (`of_bits f bits`) over `(f : Format)`.
    4. [`rattle/logic/floats/src/Tracked.antt`](/rattle/logic/floats/src/Tracked.antt#L69-L82): parameterize `Good`, `IsSum`, `Ask`, and `Asks` over `(f : Format)`.
    5. [`rattle/logic/floats/src/Proofs/Tracking.antt`](/rattle/logic/floats/src/Proofs/Tracking.antt#L604-L621): thread `(f : Format)` through `more_room`, `rounded`, `rounds`, `sum_is`, `div_val`/`div-fits`, `scale_near`, and `accurate`.
    6. [`rattle/logic/floats/src/Proofs/Using.antt`](/rattle/logic/floats/src/Proofs/Using.antt): thread `(f : Format)` through `zero_good` and `good_at`.
  - Provide thin backward-compatible `binary64` aliases (or keep default `Tracking` wrappers for `binary64` beside `TrackingFor f` / `Tracking32`) so existing `//library/core` `f64` elementary proofs compile and check with zero or minimal edits.
- **Add `binary32` (`f32`) proof tests:**
  - Add AnTT & Rattle proof tests verifying `binary32` `Tracking`, `Code`, and `Report` on:
    - Exact `f32` error-free transformations (Dekker `fast_sum`, Knuth `two_sum`, FMA `product` double-single arithmetic).
    - A polynomial evaluation / error-cancellation proof on `f32` (including `f32` subnormal/underflow boundary handling at `2^-149` and overflow range boundary at `2^124`).
  - Confirm `Report.antt` runs cleanly via `antt nf` on `binary32` programs.
- **Verification & bootstrap:**
  - Because `//logic/floats` (`RattleFloats`) is mounted in `//bazel:stated_logic` ([`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel#L84)), rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Run `quest test` (`reference-check`, `rattle-proofs`) confirming `//logic/floats`, `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Related

- [Harden library/heap VMA limits, std::net DNS parsing, bounds diagnostics, and O3 runtime](/quest/m4/heap-vma-and-runtime-hardening.md) - PR `#33` also touches `rattle/logic/floats/antt-project.json`
- [Fix documentation and skill contradictions and document buried Rattle and AnTT features](/quest/m1/docs-and-skills-truthfulness-upgrade.md) - documents `RattleFloats.Tracking`

## Hosts

- linux
- x86_64 - modifies `stated_logic` (`//logic/floats`), rebuilds `rattle/build/rattle` (stages 4 == 5), and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
