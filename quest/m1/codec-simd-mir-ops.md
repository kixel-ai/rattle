# [M] Add codec SIMD MIR ops and lower core::simd load_select/store_select to masked accesses

## Goal

Add formally specified, additive codec SIMD operations (`avg_round`, `saturating_narrow`, `rounding_shr`, `dot_pairs` for `i16×i16→i32` and `u8×i8→i16`, `sum_abs_diff`, and `widening_mul`) with proved scalar baseline lowerings to Rattle's MIR, AnTT semantics, interpreter, and `library/core`, and lower the existing proved `core::simd` `load_select`/`store_select` methods directly to MIR's masked vector memory ops instead of scalar per-lane loops—unblocking full-speed H.264/media kernels in `kodecs` when lowered to x86 AVX2, AArch64 NEON, and `wasm32` `simd128` via `mir2llvm`.

Non-goals: writing verified x86-64 O3 SIMD instruction-selection proofs for these new ops short-term (O3 can fall back to the proved baseline scalar lowering while `mir2llvm` emits native AVX2/NEON/`simd128`), duplicating `abs_diff` (already proved at [`rattle/library/core/src/simd/num.rt:17`](/rattle/library/core/src/simd/num.rt#L17) and [`integers.rt:198`](/rattle/library/core/src/simd/integers.rt#L198)), or introducing non-portable target-specific intrinsics (`_mm256_*`) into `core`.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ under our LLVM-first short-term backend strategy, define and prove portable codec SIMD MIR ops + `core::simd` contracts in `kixel-ai/rattle` (with proved scalar baseline lowerings so `library/core` compiles everywhere) and rely on `kixel-ai/rattle2`'s `mir2llvm` (+ `mir2llvm-tv`, [`kixel-ai/rattle2#596`](https://github.com/kixel-ai/rattle2/issues/596)) for cross-arch hardware vector codegen.

- **MIR syntax, denotation & encoding (`rattle/logic/semantics/`, `rattle/compiler/mir/`, `rattle/compiler/encoding/`, `rattle/compiler/proving/quote/`):**
  - Add pure, lane-exact mathematical specifications in [`rattle/logic/semantics/language/src/Syntax.antt`](/rattle/logic/semantics/language/src/Syntax.antt), [`rattle/logic/semantics/language/src/Operators.antt`](/rattle/logic/semantics/language/src/Operators.antt), and `rattle/logic/semantics/denotation/` for:
    - `avg_round` (`(a + b + 1) >> 1` on unsigned 8/16-bit lanes — H.264/AV1 half-pel motion compensation).
    - `saturating_narrow` (signed/unsigned narrowing with saturation, e.g. `i16→u8`, `i16→i8`, `i32→i16`).
    - `rounding_shr` (rounding arithmetic/logical right shift by constant/lane count).
    - `dot_pairs` (`i16×i16→i32` pairwise multiply-add matching `pmaddwd`/`sdot` and `u8×i8→i16` matching `pmaddubsw`).
    - `sum_abs_diff` (horizontal SAD across 8-bit lane groups matching `psadbw`/`uabd`+reduce; skip a separate per-lane `abs_diff` MIR op since `Simd::abs_diff` already exists at `simd/integers.rt:198`).
    - `widening_mul` (exact widening lane multiply `u8→u16`, `i16→i32`, `u16→u32`, `i32→i64`).
  - Thread the new ops through `rattle/compiler/mir/src/{operator,pack}.rt`, `rattle/compiler/proving/quote/src/operators.rt`, `rattle/compiler/interpreter/`, and `rattle/compiler/lower/`.
- **`core::simd` APIs & lowering existing `load_select`/`store_select` (`rattle/library/core/src/simd/`):**
  - Expose portable typed methods with exact AnTT lane contracts in `rattle/library/core/src/simd/` (`integers.rt`, `num.rt`) for the 6 new codec ops.
  - Lower the existing safe slice-checked `load_select` ([`rattle/library/core/src/simd/memory.rt:32`](/rattle/library/core/src/simd/memory.rt#L32)) and `store_select` ([`memory.rt:46`](/rattle/library/core/src/simd/memory.rt#L46)) methods to MIR's already-proved masked vector load/store accesses instead of scalar per-lane loops, preserving their existing contracts so tail-loop handling in `kodecs` vectorizes cleanly with zero duplicate APIs.
- **Proved scalar baseline lowering & bootstrap migration (`rattle/compiler/backend/`, [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md)):**
  - Because [`rattle/bazel/rules.bzl:122`](/rattle/bazel/rules.bzl#L122) and [`rattle/bootstrap/steps.sh:165`](/rattle/bootstrap/steps.sh#L165) compile every function in `library/core` with `object --baseline` (and [`rattle/compiler/backend/build/objects/src/emitter.rt:368`](/rattle/compiler/backend/build/objects/src/emitter.rt#L368) treats any baseline `Refusal` as a hard error), implement a proved scalar lowering for each new codec op in [`rattle/compiler/backend/codegen/baseline/src/vector/`](/rattle/compiler/backend/codegen/baseline/src/vector/) (following [`sha256.rt`](/rattle/compiler/backend/codegen/baseline/src/vector/sha256.rt)) and decline them in O3 flat lowering so O3 cleanly falls back to baseline while `mir2llvm` emits native AVX2/NEON/`simd128` vector instructions.
  - Because `library/core` will reference the new MIR intrinsics, document and verify the exact two-step bootstrap migration sequence in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) (matching PR `#16`'s discipline) so upgrading from a pre-PR `rattle` binary never breaks silently.
- **Verification:**
  - Add AnTT semantics tests, MIR interpreter differential tests against scalar reference formulas (including edge values: min/max/saturation/rounding), and baseline/O3 x86-64 differential tests confirming `library/core` compiles cleanly with `object --baseline` and produces exact results.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [mir2llvm & mir2rs: lower new Rattle MIR ops (codec SIMD, AES/SHA-512, zeroize_bytes, Relaxed/RMW atomics)](https://github.com/kixel-ai/rattle2/issues/596) - companion `rattle2` lowering & `mir2llvm-tv` validation
- [Add crypto SIMD (AES, SHA-512) and modeled zeroize_bytes MIR ops](/quest/m1/crypto-simd-and-zeroize-mir-ops.md) - sibling `m1` MIR-op quest following the same LLVM-first pattern

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` (including bootstrap migration check) and proving `logic/semantics` + `library/core..std` + `//compiler:proved` require x86-64 Linux
