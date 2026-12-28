# [M] Add crypto SIMD (AES, SHA-512) and modeled zeroize_bytes MIR ops

## Goal

Add formally specified, additive MIR operations and `library/core` APIs for hardware-accelerated AES (`simd::aes::{enc_round, enc_last, dec_round, dec_last, imc, keygen_assist}`), SHA-512 (`simd::sha512::{rounds, schedule}`), and modeled un-elidable secret wiping (`BulkOp::zeroize_bytes` exposed as `core::mem::zeroize_bytes`)—closing `klaw`/`kuic`/`kodecs-srt`/`rind` crypto gaps and cleanly replacing unmodeled `volatile` zeroization ([`anthropics/rattle#1773`](https://github.com/anthropics/rattle/issues/1773)) with zero new axioms.

Non-goals: adding unmodeled `read_volatile`/`write_volatile` MMIO semantics, writing verified x86-64 O3 AES/SHA-512 codegen proofs short-term (AES/SHA-512 MIR ops refuse verified native x86-64 linking with `Refusal::Unsupported` and lower via `mir2llvm`), or adding target-specific `core::arch` intrinsics.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ add portable AES/SHA-512 MIR ops (matching PR `#6`'s `simd::sha256` precedent) and modeled zero-axiom `BulkOp::zeroize_bytes` in `m1`, lowering AES/SHA-512 and `zeroize_bytes` (`memset_explicit` / barrier) through `mir2llvm` ([`kixel-ai/rattle2#596`](https://github.com/kixel-ai/rattle2/issues/596)).

- **AES & SHA-512 MIR ops (`rattle/logic/semantics/`, `rattle/compiler/mir/`, `rattle/library/core/src/simd/`):**
  - Reuse the exact FIPS-197 / FIPS-180-4 mathematical definitions already present in [`x86-model/x86/antt/X86/Arith/Crypto/Aes.antt`](/x86-model/x86/antt/X86/Arith/Crypto/Aes.antt) and [`x86-model/x86/antt/X86/Arith/Crypto/Sha.antt`](/x86-model/x86/antt/X86/Arith/Crypto/Sha.antt) (or mirror their pure specifications into `rattle/logic/semantics/denotation/`) to specify `simd::aes::{enc_round, enc_last, dec_round, dec_last, imc, keygen_assist}` and `simd::sha512::{rounds, schedule}` following the exact shape of [`rattle/library/core/src/simd/sha256.rt`](/rattle/library/core/src/simd/sha256.rt).
  - Thread the new ops through `rattle/compiler/mir/`, `rattle/compiler/encoding/`, `rattle/compiler/proving/quote/`, `rattle/compiler/lower/`, and `rattle/compiler/interpreter/`.
  - Return `Refusal::Unsupported` in [`rattle/compiler/backend/codegen/baseline/src/codegen.rt`](/rattle/compiler/backend/codegen/baseline/src/codegen.rt) and O3 lowering for the new AES/SHA-512 ops until verified x86-64 lowering is added, keeping `//compiler:proved` and `//compiler:verdicts` 100% green and zero-axiom.
- **Modeled `BulkOp::zeroize_bytes` (`core::mem::zeroize_bytes`):**
  - Add `zeroize_bytes` to `BulkOp` in [`rattle/logic/semantics/language/src/Syntax.antt:140`](/rattle/logic/semantics/language/src/Syntax.antt#L140), [`rattle/logic/semantics/denotation/src/Bulk.antt`](/rattle/logic/semantics/denotation/src/Bulk.antt), and [`rattle/compiler/mir/src/operator.rt:93`](/rattle/compiler/mir/src/operator.rt#L93): functionally identical to `fill_bytes(..., 0)` in MIR denotation (so separation-logic ownership and functional specs are completely sound with zero axioms), while marked non-removable across dead-store elimination in both Rattle's backend (`rattle/compiler/backend/codegen/optimizing/` + baseline emits an actual zero-store loop that passes `IsCompiledFrom` cleanly) and `mir2llvm` (lowered to `memset_explicit` / volatile-barrier IR in [`kixel-ai/rattle2#596`](https://github.com/kixel-ai/rattle2/issues/596)).
  - Expose safe `pub fn zeroize_bytes(bytes: &mut [u8])` in [`rattle/library/core/src/mem.rt`](/rattle/library/core/src/mem.rt) with `ensures { All bytes.new (λ b. b ≡ 0) }` and `#[never_panics]` / `#[total]`.
- **Bootstrap migration & verification:**
  - Document and verify the exact two-step bootstrap migration sequence in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) since `library/core` references the new MIR intrinsics.
  - Add NIST FIPS-197 AES-128/256 and FIPS-180-4 SHA-512 known-answer tests in the MIR interpreter, plus tests proving `core::mem::zeroize_bytes` preserves memory-zeroing postconditions and that verified native x86-64 O3 retains the zero-store on a dead local before return.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [mir2llvm & mir2rs: lower new Rattle MIR ops (codec SIMD, AES/SHA-512, zeroize_bytes, Relaxed/RMW atomics)](https://github.com/kixel-ai/rattle2/issues/596) - companion `rattle2` AES-NI/ARMv8-Crypto/SHA-512/`memset_explicit` lowering
- [Add codec SIMD MIR ops and safe core::simd masked load/store wrappers](/quest/m1/codec-simd-mir-ops.md) - sibling `m1` MIR-op quest
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](/quest/m4/proved-stdlib-contracts-and-condvar-timeout.md) - complementary stdlib contracts (defers unmodeled `volatile` `#1773`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` (including bootstrap migration check) and proving `logic/semantics` + `library/core..std` + `//compiler:proved` require x86-64 Linux
