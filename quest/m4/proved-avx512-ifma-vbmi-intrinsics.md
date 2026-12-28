# [M] Admit AVX-512 IFMA, VBMI, and VBMI2 instructions in asm fn

## Goal

Admit and prove 19 unmasked, non-broadcast 512-bit AVX-512 instructions in Rattle's verified `asm fn` machine and assembler—4 immediate lane rotates (`vprold`, `vprolq`, `vprord`, `vprorq`, AVX512F), 12 double-width lane shifts (`vpshldw`, `vpshldd`, `vpshldq`, `vpshrdw`, `vpshrdd`, `vpshrdq`, `vpshldvw`, `vpshldvd`, `vpshldvq`, `vpshrdvw`, `vpshrdvd`, `vpshrdvq`, AVX512_VBMI2), 2 52-bit multiply-accumulates (`vpmadd52luq`, `vpmadd52huq`, AVX512_IFMA), and 1 byte-bit-select (`vpmultishiftqb`, AVX512_VBMI)—using the semantics already present in `x86-model`, so downstream AVX-512 crates (`moq_auth`, `kuic`, `kodecs`) can write verified `asm fn` kernels using them.

Non-goals: re-modeling these instructions in `x86-model` (their semantics already exist in [`x86-model/x86/antt/X86/Insn/Simd/SimdInt.antt`](/x86-model/x86/antt/X86/Insn/Simd/SimdInt.antt) and [`x86-model/x86/antt/X86/Insn/Simd/SimdShuffle.antt`](/x86-model/x86/antt/X86/Insn/Simd/SimdShuffle.antt)), adding a 512-bit MIR codegen path or per-processor `library/core` AVX-512 wrapper build (see [`rattle/logic/assembly/README.md`](/rattle/logic/assembly/README.md#L54)), or relaxing CPU feature-gate requirements on AVX-512 verdicts.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ include proved AVX-512 IFMA/VBMI/VBMI2 `asm fn` support as a zero-axiom `m4` quest extending our cryptographic/SIMD work from PR `#6`, scoped cleanly to `asm fn` without an unplanned 512-bit MIR backend.

- **Trusted subset & CPU feature requirements ([`rattle/compiler/backend/refinement/x86/specs/Subset.antt`](/rattle/compiler/backend/refinement/x86/specs/Subset.antt)):**
  - Admit the unmasked, non-broadcast 512-bit forms of `SimdInt.doubleShift`, `SimdInt.doubleShiftImm`, and `SimdInt.vpmadd52` in `is_plain_arithmetic`, and `SimdShuffle.vpmultishiftqb` in `is_plain_shuffle` (`SimdInt.shiftImm` already admits `vprold`/`vprolq`/`vprord`/`vprorq`).
  - Add `avx512ifma` to `AVX512` alongside the already-present `avx512f`, `avx512cd`, `avx512bw`, `avx512dq`, `avx512vnni`, `avx512vbmi`, `avx512vbmi2`, and `avx512vpopcntdq` features so verdicts never claim compatibility with CPUs lacking `avx512ifma` or `avx512vbmi2`.
  - Update the CLI AVX-512 verdict notes, [`rattle/logic/assembly/README.md`](/rattle/logic/assembly/README.md#L54), and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md#L238) to explicitly name `avx512ifma` alongside `avx512vbmi2` and `avx512vbmi`.
- **`asm fn` machine, mnemonics & assembler proofs ([`rattle/logic/assembly/src/`](/rattle/logic/assembly/src/), [`rattle/compiler/backend/x86/`](/rattle/compiler/backend/x86/)):**
  - Port the Apache-2.0 `asm fn` mnemonics, encodings, and backend refinement proofs (`by_lanes`, `Funnels`, `vpmadd52*`, `vpmultishiftqb`) for all 19 instructions from `openrattleorg/rattle` / `rattle-foundation/rattle`, leaving `x86-model` unchanged unless a missing decoder/encoding case is verified to be absent.
  - Add negative tests confirming masked or embedded-broadcast encodings of these 19 instructions remain rejected by `Subset.antt`, and confirm ordinary x86-64-v3 builds stay byte-identical.
- **Verification & bootstrap:**
  - Record Apache-2.0 provenance (source repo, PR/commit SHA, author).
  - Add an `asm fn` verification test crate under `rattle/tests/programs/assembly/` exercising the new instructions under the AVX-512 processor target, and guard any host execution test by CPUID (`avx512ifma` + `avx512vbmi` + `avx512vbmi2`).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), run `quest test` (`reference-check`), and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
