# [M] Add proved AVX-512 IFMA and VBMI intrinsics to x86-model, compiler, and core

## Goal

Model, lower, and prove the 19 AVX-512 IFMA and VBMI instructions (`vpmadd52luq`, `vpmadd52huq`, `vpshld`, `vpshrd`, `vpshldv`, `vpshrdv`, `vpmultishiftqb`, 512-bit unmasked/non-broadcast forms) against `x86-model` and expose them in `library/core`, complementing PR `#6` (`clmul`/`sha256`/bit moves) for high-throughput big-integer and cryptographic routines in `moq_auth`, `kuic`, and `kodecs`.

Non-goals: adding non-x86-64 ISA instructions inside `rattle/compiler/backend`, adding unproved inline assembly escapes, or relaxing CPU feature-gate checks on AVX-512 verdicts.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ include proved AVX-512 IFMA/VBMI intrinsics as a zero-axiom `m4` quest extending our PR `#6` intrinsic work.

- **x86 model & logic ([`x86-model/`](/x86-model/), [`rattle/logic/`](/rattle/logic/)):**
  - Port the Apache-2.0 instruction encodings, decoders, semantics, and `asm fn` machine proofs for the 19 AVX-512 IFMA/VBMI instructions (`vpmadd52luq`, `vpmadd52huq`, `vpshld*`, `vpshrd*`, `vpmultishiftqb`) from `openrattleorg/rattle` / `rattle-foundation/rattle`, updating the AVX-512 target feature requirement to include `avx512ifma` alongside `avx512vbmi`.
- **Compiler backend & `core` exposure ([`rattle/compiler/backend/x86/`](/rattle/compiler/backend/x86/), [`rattle/library/core/src/intrinsics.rt`](/rattle/library/core/src/intrinsics.rt)):**
  - Allow the 19 unmasked/non-broadcast 512-bit instructions in the verified assembler/subset, wire their proofs (`by_lanes`, `Funnels`, `vpmadd52*`, `vpmultishiftqb`), and expose typed intrinsics with AnTT specs in `library/core` (matching PR `#6`'s conventions).
  - Ensure AVX-512 verdict notes explicitly report the `avx512ifma` + `avx512vbmi` requirement and that non-AVX-512 x86-64-v3 builds remain byte-identical.
- **Bootstrap migration & verification:**
  - Record Apache-2.0 provenance (source repo, PR/commit SHA, author).
  - Document and verify the exact bootstrap migration sequence in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if a pre-PR `rattle` binary cannot compile the updated `library/core` in one pass (same policy as PR `#16`).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), run differential hardware/interpreter tests on an AVX-512-IFMA/VBMI host (or guard hardware execution by CPUID), and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Hosts

- linux
- x86_64 - models `x86-model`, rebuilds `rattle/build/rattle`, and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
