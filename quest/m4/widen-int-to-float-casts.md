# [S] Implement FloatCast and generic rounded_from for all 12 integer types

## Goal

Implement and prove zero-axiom `FloatCast<f32>` and `FloatCast<f64>` for all 12 primitive integer types (`u8`..`u128`, `usize`, `i8`..`i128`, `isize`), generalize `f64::rounded_from<T: FloatCast<f64>>`, and add `f32::rounded_from<T: FloatCast<f32>>` in `library/core` so native Rattle code can convert any integer to the nearest IEEE 754 float without `core::intrinsics::rounding_cast` or unprovable exactness preconditions on `as`.

Non-goals: adding the 17 `f32::*_nearest` elementary math methods or vectorizing `Simd<f64, N>` `Elementary` (both dropped from `#92` because neither has cited consumers—`f32` already proves `Near32` at $2^{-52}$ plus deterministic `same`, and `Simd<f64, N>` already vectorizes the 7 hot transcendentals via `core::simd::StdFloat`), or modifying compiler/MIR/`stated_logic` code.

## Plan

Decided 2026-12-28 (maintainer, `/quest-import` `#92`): ✅ plan only Item 3 of `https://github.com/kixel-ai/rattle/issues/92` (`widen-int-to-float-casts.md`, owning `## Closes` for `#92`) and drop Items 1 (17 `f32::*_nearest`) and 2 (`Simd<f64, N>` `Elementary`) because neither has cited consumers (rejected: planning Items 1 or 2 now).
Decided 2026-12-28 (maintainer, `/quest-import` `#92`): ✅ generalize `f64::rounded_from<T: FloatCast<f64>>(number: T) -> f64` and add `f32::rounded_from<T: FloatCast<f32>>(number: T) -> f32` alongside all 12 integer `FloatCast<f32>` / `FloatCast<f64>` impls as the clean long-term API (`f64::rounded_from` currently has 0 callers in `rattle/`; rejected: keeping `f64::rounded_from(i64)` concrete).

- **Add `FloatCast<f32>` and `FloatCast<f64>` for all 12 primitive integer types ([`rattle/library/core/src/num/casts.rt`](/rattle/library/core/src/num/casts.rt#L9-L150)):**
  - `#[lang = "float_cast"] pub trait FloatCast<To>` currently implements float-to-float and float-to-int conversions only, whereas [`rattle/library/core/src/num/maybe_nan.rt`](/rattle/library/core/src/num/maybe_nan.rt#L105-L125) already implements `FloatCast<MaybeNan<f32>>` and `FloatCast<MaybeNan<f64>>` for all 12 integer types via `const fn cast(self) { rounding_cast(self) }` using `IsOfUnsigned` / `IsOfSigned` ([`rattle/library/core/specs/Numbers/F64/Plain.antt`](/rattle/library/core/specs/Numbers/F64/Plain.antt#L41-L45)).
  - Mirror those 24 impls directly for `f32` and `f64` via `rounding_cast(self)` with `IsOfUnsigned` / `IsOfSigned` postconditions. MIR ([`rattle/logic/semantics/language/src/Operators.antt`](/rattle/logic/semantics/language/src/Operators.antt#L265-L274) & [`#L295-L300`](/rattle/logic/semantics/language/src/Operators.antt#L295-L300)), baseline x86-64 `LongToFloat` ([`rattle/compiler/backend/codegen/baseline/refinement/specs/Internal/Number/Cast.antt`](/rattle/compiler/backend/codegen/baseline/refinement/specs/Internal/Number/Cast.antt#L75-L101)), and O3 ([`rattle/compiler/backend/codegen/optimizing/tests/accepted/src/main.rt`](/rattle/compiler/backend/codegen/optimizing/tests/accepted/src/main.rt#L28-L36)) already support `rounding_cast` for all 12 widths including `i128`/`u128` -> `f32`/`f64`; large `u128` rounds to `f32::INFINITY` (never NaN), so there is no NaN obligation.
  - Zero compiler or `stated_logic` edits are needed, and this work does NOT depend on [`generalize-rattle-floats-tracking-binary32.md`](/quest/m4/generalize-rattle-floats-tracking-binary32.md).
- **Generalize `f64::rounded_from` and add `f32::rounded_from` ([`rattle/library/core/src/num.rt`](/rattle/library/core/src/num.rt#L53-L61)):**
  - Replace concrete `pub fn rounded_from(number: i64) -> f64` (0 callers in-tree) with generic `pub const fn rounded_from<T: FloatCast<f64>>(number: T) -> f64` (preserving `ensures { T-FloatCast.cast_gives number result }`) and add matching `f32::rounded_from<T: FloatCast<f32>>(number: T) -> f32`.
- **Verification & bootstrap:**
  - Add proof and runtime/boundary tests covering signed, unsigned, 64-bit, and 128-bit edge values (including `u128::MAX -> f32::INFINITY`, `i128::MIN`, and halfway rounding boundaries).
  - Because editing `library/core` changes `hash_compiler`, rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- https://github.com/kixel-ai/rattle/issues/92

## Related

- [Generalize RattleFloats.Tracking to binary32 (f32)](/quest/m4/generalize-rattle-floats-tracking-binary32.md) - complementary `f32` proof tooling (no dependency)
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - sibling `m4` stdlib contract improvements

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
