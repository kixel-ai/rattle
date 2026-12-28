# [M] Add crypto SIMD (AES, SHA-512) and tested-retention zeroize_bytes MIR ops

## Goal

Add formally specified, additive MIR operations and `library/core` APIs for hardware-accelerated AES (`simd::aes::{enc_round, enc_last, dec_round, dec_last, imc, keygen_assist}`), SHA-512 (`simd::sha512::{rounds, schedule}`), and secret wiping (`BulkOp::zeroize_bytes` exposed as `core::mem::zeroize_bytes`, with proved functional zeroing and tested dead-store retention across every compiler backend/optimizer)—closing `klaw`/`kuic`/`kodecs-srt`/`rind` crypto gaps and cleanly replacing unmodeled `volatile` zeroization ([`anthropics/rattle#1773`](https://github.com/anthropics/rattle/issues/1773)) with zero new axioms.

Non-goals: adding unmodeled `read_volatile`/`write_volatile` MMIO semantics, writing verified x86-64 O3 AES-NI/SHA-512 instruction-selection proofs short-term (baseline uses a proved scalar fallback while `mir2llvm` emits native hardware crypto instructions), formally proving dead-store retention in `IsCompiledFrom` (retention is explicitly tested rather than proved), or adding target-specific `core::arch` intrinsics.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ add portable AES/SHA-512 MIR ops with proved scalar baseline lowerings (matching PR `#6`'s `simd::sha256` precedent) and `BulkOp::zeroize_bytes` in `m1`, lowering AES/SHA-512 and `zeroize_bytes` (`memset_explicit` / volatile barrier) through `mir2llvm` ([`kixel-ai/rattle2#596`](https://github.com/kixel-ai/rattle2/issues/596)).

- **AES & SHA-512 MIR ops (`rattle/logic/semantics/`, `rattle/compiler/mir/`, `rattle/library/core/src/simd/`):**
  - Reuse the exact FIPS-197 / FIPS-180-4 mathematical definitions already present in [`x86-model/x86/antt/X86/Arith/Crypto/Aes.antt`](/x86-model/x86/antt/X86/Arith/Crypto/Aes.antt) and [`x86-model/x86/antt/X86/Arith/Crypto/Sha.antt`](/x86-model/x86/antt/X86/Arith/Crypto/Sha.antt) (or mirror their pure specifications into `rattle/logic/semantics/denotation/`) to specify `simd::aes::{enc_round, enc_last, dec_round, dec_last, imc, keygen_assist}` and `simd::sha512::{rounds, schedule}` following the exact shape of [`rattle/library/core/src/simd/sha256.rt`](/rattle/library/core/src/simd/sha256.rt).
  - Thread the new ops through `rattle/compiler/mir/`, `rattle/compiler/encoding/`, `rattle/compiler/proving/quote/`, `rattle/compiler/lower/`, and `rattle/compiler/interpreter/`.
  - Because [`rattle/bazel/rules.bzl:122`](/rattle/bazel/rules.bzl#L122) and [`rattle/bootstrap/steps.sh:165`](/rattle/bootstrap/steps.sh#L165) compile every function in `library/core` with `object --baseline` ([`rattle/compiler/backend/build/objects/src/emitter.rt:368`](/rattle/compiler/backend/build/objects/src/emitter.rt#L368)), give the AES and SHA-512 ops proved scalar baseline lowerings in [`rattle/compiler/backend/codegen/baseline/src/vector/`](/rattle/compiler/backend/codegen/baseline/src/vector/) (mirroring [`sha256.rt`](/rattle/compiler/backend/codegen/baseline/src/vector/sha256.rt)) and decline them in O3 flat lowering so O3 falls back cleanly to baseline while `mir2llvm` lowers them to x86 AES-NI/VAES/SHA-512 and ARMv8 Crypto instructions.
- **`BulkOp::zeroize_bytes` (`core::mem::zeroize_bytes`) with explicit tested-retention boundary:**
  - Add `zeroize_bytes` to `BulkOp` in [`rattle/logic/semantics/language/src/Syntax.antt:140`](/rattle/logic/semantics/language/src/Syntax.antt#L140), [`rattle/logic/semantics/denotation/src/Bulk.antt`](/rattle/logic/semantics/denotation/src/Bulk.antt), and [`rattle/compiler/mir/src/operator.rt:93`](/rattle/compiler/mir/src/operator.rt#L93): functionally equivalent to `fill_bytes(..., 0)` in MIR denotation (so separation-logic ownership and functional zeroing are proved with zero axioms).
  - Preserve `BulkOp::zeroize_bytes` as non-removable across dead-store elimination in **every** compiler backend and optimizer:
    - MIR optimizer (`rattle/compiler/backend/passes/optimize/`),
    - baseline generator (`rattle/compiler/backend/codegen/baseline/`),
    - quick generator ([`rattle/compiler/backend/codegen/quick/src/scalars/intrinsics.rt:158`](/rattle/compiler/backend/codegen/quick/src/scalars/intrinsics.rt#L158)),
    - O3 dead-store sweep ([`rattle/compiler/backend/codegen/optimizing/passes/alloc/src/sweep.rt`](/rattle/compiler/backend/codegen/optimizing/passes/alloc/src/sweep.rt)),
    - and `mir2llvm` (`memset_explicit` / volatile barrier in [`kixel-ai/rattle2#596`](https://github.com/kixel-ai/rattle2/issues/596)).
  - Expose safe `pub fn zeroize_bytes(bytes: &mut [u8])` in [`rattle/library/core/src/mem.rt`](/rattle/library/core/src/mem.rt) with `ensures { All bytes.new (λ b. b ≡ 0) }` and `#[never_panics]` / `#[total]`.
  - Explicitly document in [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) and `core::mem::zeroize_bytes`'s API docs that **functional zeroing is proved, whereas dead-store retention on dead buffers is enforced by backend code and verified by tests, not proved by `//compiler:proved`**.
- **Bootstrap migration & verification:**
  - Document and verify the exact two-step bootstrap migration sequence in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) since `library/core` references the new MIR intrinsics.
  - Add NIST FIPS-197 AES-128/256 and FIPS-180-4 SHA-512 known-answer tests across both the MIR interpreter and baseline/O3 x86-64 execution, plus dead-local wipe retention tests covering **every** generator (`baseline`, `quick`, `optimizing`) and the MIR optimizer (`passes/optimize`) confirming emitted code still stores zeros before returning.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [mir2llvm & mir2rs: lower new Rattle MIR ops (codec SIMD, AES/SHA-512, zeroize_bytes, Relaxed/RMW atomics)](https://github.com/kixel-ai/rattle2/issues/596) - companion `rattle2` AES-NI/ARMv8-Crypto/SHA-512/`memset_explicit` lowering
- [Add codec SIMD MIR ops and safe core::simd masked load/store wrappers](https://github.com/kixel-ai/rattle/pull/35) - sibling MIR-op change that this one can follow
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - complementary stdlib contracts (defers unmodeled `volatile` `#1773`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` (including bootstrap migration check) and proving `logic/semantics` + `library/core..std` + `//compiler:proved` require x86-64 Linux
