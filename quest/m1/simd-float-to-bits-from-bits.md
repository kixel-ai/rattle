# [S] Expose lane-wise to_bits and from_bits on SimdFloat

## Goal

Expose proved lane-wise `to_bits` and `from_bits` on `Simd<f32, N>` and `Simd<f64, N>` across all `SupportedLaneCount`s (`N ∈ {1, 2, 4, 8, 16, 32, 64}`) via `core::simd::num::SimdFloat` (already re-exported by `core::simd::prelude` and `std::simd::prelude`), backed by the existing proved `pub(crate)` `transmute` helpers in [`rattle/library/core/src/simd/casts.rt:242-278`](/rattle/library/core/src/simd/casts.rt#L242-L278), with exact forward and round-trip AnTT lane-bit contracts and zero new axioms, `unproved` modules, or compiler/MIR changes.

Non-goals: adding inherent `to_bits`/`from_bits` methods directly on `Simd<{f32,f64}, N>`, changing the `pub(crate)` helpers in `casts.rt` (or their elementary-function callers/proofs), introducing `f16` or `MaybeNan` SIMD lanes, adding new MIR ops or compiler/bootstrap-migration steps, coupling this to `round_ties_even` ([#155](https://github.com/kixel-ai/rattle/issues/155)) or codec SIMD MIR ops ([`/quest/m1/codec-simd-mir-ops.md`](/quest/m1/codec-simd-mir-ops.md)), or adding `wasm32+simd128` execution targets in `kixel-ai/rattle` (off-x86-64 / `wasm32` lowering of `Intrinsic::Transmute` lives in `kixel-ai/rattle2`).

## Plan

Decided 2026-12-29 (triage, `/quest-import` `#160`): ✅ plan standalone `[S]` quest `/quest/m1/simd-float-to-bits-from-bits.md` exposing `to_bits`/`from_bits` on `SimdFloat` (matching Rust `portable_simd` and `core::simd` conventions; zero inherent `Simd<{f32,f64}, N>` impls or external `SimdFloat` impls exist in-tree), keeping the `pub(crate)` `casts.rt` helpers untouched and decoupled from `codec-simd-mir-ops.md` and `#155` (rejected: inherent methods on `Simd<{f32,f64}, N>`, which diverge from Rust `portable_simd` and cannot be used generically through `SimdFloat`; folding into `/quest/m1/codec-simd-mir-ops.md` or `#155`, which would block a zero-MIR change behind unrelated MIR ops and two-step bootstrap migrations; inline `[XS]` fix, since `library/core` `.rt` edits change `hash_compiler` and require a seeded bootstrap rebuild plus full stdlib/compiler proof gates).

- **Exact IEEE-754 bit-cast semantics:**
  - `Simd<f32, N>` and `Simd<f64, N>` lanes are plain IEEE `Float` values ([`rattle/library/core/src/simd.rt:61-73`](/rattle/library/core/src/simd.rt#L61-L73); `MaybeNan` is not a `SimdElement` and no `f16` exists), so `to_bits` and `from_bits` preserve sign, exponent, quiet/signaling bit, and NaN payload bit-for-bit without canonicalization or numeric conversion — matching scalar `f32::{to_bits,from_bits}` ([`rattle/library/core/src/num/floats.rt:195-207`](/rattle/library/core/src/num/floats.rt#L195-L207)) and `f64::{to_bits,from_bits}` ([`rattle/library/core/src/num.rt:84-96`](/rattle/library/core/src/num.rt#L84-L96)).
  - Keep the existing `pub(crate)` helpers in [`rattle/library/core/src/simd/casts.rt:242-278`](/rattle/library/core/src/simd/casts.rt#L242-L278) (`bits_to_floats`, `floats_to_bits`, `words_to_reals`, `reals_to_words`, proved by hand in [`rattle/library/core/proofs/Numbers/Simd/Casts.antt:71-165`](/rattle/library/core/proofs/Numbers/Simd/Casts.antt#L71-L165) via [`Rereading.antt:101-130`](/rattle/library/core/proofs/Numbers/Simd/Rereading.antt#L101-L130) and exported in [`Lib.antt:1355-1357`](/rattle/library/core/proofs/Lib.antt#L1355-L1357)) untouched so existing proofs in [`NarrowLanes.antt`](/rattle/library/core/proofs/Numbers/Elementary/NarrowLanes.antt#L70-L83), [`Lanes.antt`](/rattle/library/core/proofs/Numbers/Elementary/Lanes.antt#L66-L82), and [`Faithful/Goals.antt`](/rattle/library/core/proofs/Numbers/Elementary/Faithful/Goals.antt#L49-L262) have zero churn.
- **Spec (`rattle/library/core/specs/Numbers/Simd.antt`):**
  - Import `use RattleIeee.Bits` (alongside `use RattleIeee.Arithmetic` and `use RattleIeee.Compare` at [`Simd.antt:10-11`](/rattle/library/core/specs/Numbers/Simd.antt#L10-L11)) — do **not** bare-import `to_bits`/`of_bits` because [`Simd.antt:19`](/rattle/library/core/specs/Numbers/Simd.antt#L19) already imports `from_bits`/`to_bits` from `RattleLanguage.Value` for signed integer `not`.
  - Extend `pub record FloatLane` ([`Simd.antt:183-200`](/rattle/library/core/specs/Numbers/Simd.antt#L183-L200)) with `pub to_bits : Float → ℕ` and `pub from_bits : ℕ → Float`, wired in `abbrev pub float` ([`Simd.antt:202-222`](/rattle/library/core/specs/Numbers/Simd.antt#L202-L222)) to `Bits.to_bits format` and `Bits.of_bits format`.
  - By `abbrev`, `specs.simd.f32.{to_bits,from_bits}` and `specs.simd.f64.{to_bits,from_bits}` are definitionally equal to `specs.bits.{of_f32,to_f32}` ([`Bits.antt:76-80`](/rattle/library/core/specs/Numbers/Bits.antt#L76-L80)) and `specs.f64.{to_bits,from_bits}` ([`F64.antt:39-43`](/rattle/library/core/specs/Numbers/F64.antt#L39-L43)), respectively.
- **Trait & impls (`rattle/library/core/src/simd/num.rt`, `rattle/library/core/src/simd/floats.rt`):**
  - Extend `pub trait SimdFloat` ([`num.rt:100-131`](/rattle/library/core/src/simd/num.rt#L100-L131)) with an unbounded associated type `type Bits;` (matching `type Scalar;` and `type Mask;` at `num.rt:101-102`), `ghost bits: { Self-Bits → List ℕ };` (matching `Self-Scalar` / `Self-Mask` at `num.rt:106-107`), and both methods using parameter name `value` on `from_bits` so it does not shadow `ghost bits`:
    ```rattle
    fn to_bits(self) -> Self::Bits
        ensures { bits result ≡ specs.simd.map lane.to_bits (lanes self) }
        ensures back { specs.simd.map lane.from_bits (bits result) ≡ lanes self };

    fn from_bits(value: Self::Bits) -> Self
        ensures { lanes result ≡ specs.simd.map lane.from_bits (bits value) }
        ensures back { specs.simd.map lane.to_bits (lanes result) ≡ bits value };
    ```
  - Neither method requires a `requires` precondition: `Simd<u32, N>` and `Simd<u64, N>` already supply automatic per-lane range bounds (`< 2 ^ 32` / `< 2 ^ 64`, definitionally equal to `2 * RattleIeee.Bits.top {binary32,binary64}`) via `range-lanes`, matching the two-clause `ensures` / `ensures back` pattern of `Simd::cast_signed` ([`casts.rt:82-85`](/rattle/library/core/src/simd/casts.rt#L82-L85)). Both methods inherit `#![total]` ([`core/src/lib.rt:7`](/rattle/library/core/src/lib.rt#L7)) and `("", no_more)` ([`core/specs/Allows.antt:12`](/rattle/library/core/specs/Allows.antt#L12)).
  - In [`rattle/library/core/src/simd/floats.rt:13-56,204-207`](/rattle/library/core/src/simd/floats.rt#L13-L56), import `bits_to_floats, floats_to_bits, reals_to_words, words_to_reals` from `crate::simd::casts`, extend the `floats!` macro with `$Bits:ident $to_bits:ident $from_bits:ident`, and implement `type Bits = Simd<$Bits, N>;`, `ghost bits = { λ vector. vector };`, `#[inline] fn to_bits(self) -> Simd<$Bits, N> { $to_bits(self) }`, and `#[inline] fn from_bits(value: Simd<$Bits, N>) -> Self { $from_bits(value) }` for both `f32`/`u32` and `f64`/`u64`.
  - No `library/std` changes are needed: [`rattle/library/core/src/simd/prelude.rt:6-9`](/rattle/library/core/src/simd/prelude.rt#L6-L9) already re-exports `SimdFloat` and all `f32x*`/`f64x*`/`u32x*`/`u64x*` aliases, and [`rattle/library/std/src/lib.rt:58`](/rattle/library/std/src/lib.rt#L58) already re-exports `core::simd`.
- **Proofs (`rattle/library/core/proofs/Numbers/Simd/Floats.antt`):**
  - `Numbers.Simd.Floats` is already a `pub mod` in [`rattle/library/core/proofs/Numbers/Simd.antt:16`](/rattle/library/core/proofs/Numbers/Simd.antt#L16), so goal answers placed there are picked up automatically without editing `Lib.antt`.
  - Use existing `map_back` from [`rattle/library/core/specs/Lemmas/Numbers/Lanes.antt:45-50`](/rattle/library/core/specs/Lemmas/Numbers/Lanes.antt#L45-L50) and `to_bits-of_bits` from [`rattle/logic/sep/src/Proofs/Ieee/Bits.antt:55-57`](/rattle/logic/sep/src/Proofs/Ieee/Bits.antt#L55-L57) (following [`Blocks.antt:57-111`](/rattle/library/core/proofs/Numbers/Simd/Blocks.antt#L57-L111), [`NarrowLanes.antt:80-83`](/rattle/library/core/proofs/Numbers/Elementary/NarrowLanes.antt#L80-L83), and [`Lanes.antt:78-82`](/rattle/library/core/proofs/Numbers/Elementary/Lanes.antt#L78-L82)) to discharge:
    - `to_bits` forward (`returns`): invert `it.{floats_to_bits,reals_to_words}.ensures.value` (`self ≡ map (of_bits f) result`) via `ap (map (to_bits f))` + `map_back` + `to_bits-of_bits` using `it.{floats_to_bits,reals_to_words}.{range-length,range-lanes}`.
    - `to_bits` round-trip (`returns-clause-back`): `sym it.{floats_to_bits,reals_to_words}.ensures.value` (or closed directly by `simd-default_tactic`).
    - `from_bits` forward (`returns`): matches `it.{bits_to_floats,words_to_reals}.ensures.value` directly.
    - `from_bits` round-trip (`returns-clause-back`): `ap (map (to_bits f)) it.{bits_to_floats,words_to_reals}.ensures.value` composed with `map_back` + `to_bits-of_bits` using the parameter's lane-range facts (`it.ranges.value!-{length,lanes}`; confirm exact field names via `bazel run //library/core:core.dev -- --only simd-floats-impl-SimdFloat`).
- **Tests, rebuild & landing gates:**
  - Add runtime differential tests in [`rattle/tests/library/simd/floats.rt`](/rattle/tests/library/simd/floats.rt) or [`rattle/tests/library/simd/casts.rt`](/rattle/tests/library/simd/casts.rt) (both set `optimize_too = True` in [`rattle/tests/library/simd/BUILD.bazel:14-36`](/rattle/tests/library/simd/BUILD.bazel#L14-L36), testing baseline and `-O3`) covering `f32` and `f64` across `N = 1, 2, 4, 8, 16` on finite values, `+0.0`, `-0.0`, subnormals, `±∞`, and distinct quiet, signaling, and negative NaN payloads, asserting exact `u32`/`u64` bit equality (not `is_same`, which collapses NaNs) against scalar `{f32,f64}::{to_bits,from_bits}` and vector round-trips under `black_box`.
  - Add downstream contract proof tests in [`rattle/tests/library/simd/contracts/src/lib.rt`](/rattle/tests/library/simd/contracts/src/lib.rt) (`//tests/library/simd/contracts:vector_contracts`, using `core::simd::prelude::*`) proving forward lane bit mapping and both round-trips (`Simd::from_bits(v.to_bits()) ≡ v` and `Simd::from_bits(b).to_bits() ≡ b`) for `f32x4` and `f64x4` with `default_tactic` alone.
  - Because [`rattle/bootstrap/steps.sh:72-78`](/rattle/bootstrap/steps.sh#L72-L78) (`hash_compiler`) hashes `library/core` `.rt` sources (zero MIR/intrinsic changes, so no two-step migration or `rattle/bootstrap/README.md` update is needed), run a standard single-step seeded rebuild (`cd rattle && ./bootstrap.sh /abs/path/to/seed-rattle`, confirming byte-identical stages 4 and 5 on `x86_64-linux`), then run `quest test --tier gate` (`reference-check` and `rattle-proofs`) and `cd rattle && bazel test //tests/library/simd/...` with zero new axioms or `unproved` modules.

## Closes

- [#160](https://github.com/kixel-ai/rattle/issues/160)

## Related

- [core: add IEEE float rounding ops (round_ties_even, floor, trunc; scalar & Simd) and core::hint::cold_path](https://github.com/kixel-ai/rattle/issues/155) - sibling Opus float/SIMD unblock; independent (not a prerequisite)
- [Add MaybeNan and StdFloat round_ties_even](/quest/m1/round-ties-even-maybenan-and-simd.md) - sibling `m1` float/SIMD quest owning `#155`; independent (not a prerequisite)
- [Add codec SIMD MIR ops and lower core::simd load_select/store_select to masked accesses](/quest/m1/codec-simd-mir-ops.md) - sibling `m1` SIMD quest; independent (no MIR changes needed here)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
