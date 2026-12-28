# [M] Add Ordering::Relaxed and direct atomic fetch_{and,or,xor,nand,min,max} RMWs

## Goal

Add `Ordering::Relaxed` to Rattle's MIR memory model, prover, and `core::sync::atomic` (unblocking 1,500+ relaxed counter/flag/metric sites across `moq`, `moq.pro`, and `klaw` without spurious `Acquire`/`Release`/`SeqCst` fences on AArch64 and Wasm), and lower `core::sync::atomic` `fetch_and`, `fetch_or`, `fetch_xor`, `fetch_nand`, `fetch_min`, and `fetch_max` directly to MIR's already-modeled atomic RMWs instead of CAS loops.

Non-goals: adding non-standard `Consume` ordering, weakening `Acquire`/`Release`/`SeqCst` synchronization guarantees, or weakening x86-TSO refinement proofs.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ add `Ordering::Relaxed` and eliminate CAS loops for bitwise/min/max atomic fetches in `m2`, with matching `mir2llvm` `monotonic`/`atomicrmw` lowering tracked in [`kixel-ai/rattle2#596`](https://github.com/kixel-ai/rattle2/issues/596).

- **`Ordering::Relaxed` in MIR semantics & checker (`rattle/logic/semantics/`, `rattle/logic/checker/`, `rattle/compiler/mir/`):**
  - Add `relaxed` to `Ordering` in [`rattle/logic/semantics/language/src/Syntax.antt:143`](/rattle/logic/semantics/language/src/Syntax.antt#L143) and `rattle/compiler/mir/src/operator.rt`, defining its synchronization semantics soundly in `rattle/logic/semantics/machine/` and `rattle/logic/checker/` (atomicity without happens-before release/acquire ownership transfer — zero new axioms, preserving data-race freedom).
  - Verify `rattle/compiler/backend/refinement/` accepts `relaxed` cleanly under `x86-model`'s x86-TSO memory model (where x86-64 `mov` / `lock` instructions already provide stronger ordering than `Relaxed`, so x86-64 lowering is both fast and trivially sound).
  - Expose `Ordering::Relaxed` in [`rattle/library/core/src/sync/atomic.rt`](/rattle/library/core/src/sync/atomic.rt) and update `rattle/library/core/README.md` / [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
- **Direct atomic RMWs (`fetch_and`, `fetch_or`, `fetch_xor`, `fetch_nand`, `fetch_min`, `fetch_max`):**
  - [`Syntax.antt:248`](/rattle/logic/semantics/language/src/Syntax.antt#L248) (`can_fetch`) already models `bit_and`, `bit_or`, `bit_xor`, `bit_nand`, `min`, and `max` on atomic fetch statements, yet `core::sync::atomic` currently emulates them with compare-exchange retry loops ([`rattle/library/core/README.md:167`](/rattle/library/core/README.md#L167)).
  - Wire `core::sync::atomic` methods directly to MIR `fetch` intrinsics (lowering to native `lock and`/`or`/`xor` or minimal `cmpxchg` in x86-64 backend and direct LLVM `atomicrmw` in `mir2llvm`), proving contract equivalence for every integer atomic type (`AtomicU8..U64`, `AtomicI8..I64`, `AtomicUsize`, `AtomicIsize`).
- **Bootstrap migration & verification:**
  - Document and verify any bootstrap migration step in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if `library/core` references `Ordering::Relaxed` or new `fetch_*` intrinsics before stage 1.
  - Add AnTT machine tests verifying `Relaxed` cannot smuggle non-atomic happens-before proofs (negative soundness test) while allowing atomic counters/flags, plus interpreter and native x86-64 tests for all direct `fetch_*` operations.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [mir2llvm & mir2rs: lower new Rattle MIR ops (codec SIMD, AES/SHA-512, zeroize_bytes, Relaxed/RMW atomics)](https://github.com/kixel-ai/rattle2/issues/596) - companion `rattle2` lowering of `Relaxed` (`monotonic`) and direct `atomicrmw`

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `logic/semantics` + `library/core..std` + `//compiler:proved` require x86-64 Linux
