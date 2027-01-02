# [M] Weaken Ordering::Relaxed to true relaxed semantics and give fences real semantics

## Goal

Weaken the existing `Ordering::Relaxed` variant ([`rattle/library/core/src/sync/atomic.rt:17`](/rattle/library/core/src/sync/atomic.rt#L17), which currently acts as acquire/release per [`rattle/docs/REFERENCE.md:463`](/rattle/docs/REFERENCE.md#L463)) to true relaxed (`monotonic`) semantics in Rattle's MIR memory model, prover, and `core::sync::atomic` after auditing and migrating every existing in-tree caller that relies on acquire/release synchronization and giving `fence(Acquire)`/`Release`/`AcqRel` real semantics—eliminating spurious `Acquire`/`Release` fences on AArch64 and Wasm across 1,500+ relaxed counter/flag/metric sites in `moq`, `moq.pro`, and `klaw`.

Non-goals: lowering `core::sync::atomic` `fetch_and`/`fetch_or`/`fetch_xor`/`fetch_nand`/`fetch_min`/`fetch_max` to MIR `Intrinsic::Fetch` (split into parallel quest [`/quest/m2/direct-atomic-rmws.md`](/quest/m2/direct-atomic-rmws.md)), adding non-standard `Consume` ordering, weakening `Acquire`/`Release`/`SeqCst` synchronization guarantees, or weakening x86-TSO refinement proofs.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`) and split 2026-12-28 (planning audit, `/quest-plan`): ✅ keep this quest focused on weakening `Ordering::Relaxed` + giving non-`SeqCst` fences real semantics while splitting direct atomic RMW lowering (`fetch_and`/`or`/`xor`/`nand`/`min`/`max`) into parallel [`/quest/m2/direct-atomic-rmws.md`](/quest/m2/direct-atomic-rmws.md), with matching `mir2llvm` `monotonic` lowering tracked in [`kixel-ai/rattle2#596`](https://github.com/kixel-ai/rattle2/issues/596).

- **Mandatory audit & migration of existing `Ordering::Relaxed` sites (`rattle/library/`, `rattle/compiler/`):**
  - Because `Ordering::Relaxed` already exists and currently enforces acquire/release ordering, first audit **every** existing `Ordering::Relaxed` call site across `rattle/library/` and `rattle/compiler/`—explicitly including `rattle/library/heap/src/hints.rt`, `rattle/library/heap/src/alloc/lent.rt`, `rattle/library/std/src/thread.rt`, and compiler work queues—and upgrade any site that relies on cross-thread synchronization (or proved happens-before transfer) to `Ordering::Acquire`, `Ordering::Release`, or `Ordering::AcqRel` before weakening `Relaxed`.
- **Give non-`SeqCst` fences real semantics before weakening `Relaxed` ([`rattle/library/core/src/sync/atomic.rt:24-31`](/rattle/library/core/src/sync/atomic.rt#L24-L31), [`rattle/logic/semantics/README.md:73`](/rattle/logic/semantics/README.md#L73)):**
  - Today `core::sync::atomic::fence` skips `Acquire`, `Release`, and `AcqRel` as no-ops because every atomic read/write already acquires/releases; once `Relaxed` weakens to `monotonic`, standard idioms like `while !flag.load(Relaxed) {}; fence(Acquire); read(data)` would break on AArch64 and stop proving.
  - Before weakening `Relaxed`, give `fence(Acquire)`, `fence(Release)`, and `fence(AcqRel)` real semantics—either by adding acquire/release fences to MIR (`Syntax.antt`, `logic/semantics`, `logic/checker`, and `mir2llvm`) or by lowering them conservatively to MIR's existing `SeqCst` `fence` intrinsic ([`rattle/logic/semantics/language/src/Syntax.antt:158`](/rattle/logic/semantics/language/src/Syntax.antt#L158), rather than `atomic.rt`'s local-variable swap which does not order prior relaxed loads on AArch64 without LSE)—and add an acquire/release fence litmus test covering `Relaxed` load/store paired with `fence(Acquire)`/`fence(Release)`.
- **True `relaxed` ordering in MIR semantics & checker (`rattle/logic/semantics/`, `rattle/logic/checker/`, `rattle/compiler/mir/`):**
  - Add `relaxed` to `Ordering` in [`rattle/logic/semantics/language/src/Syntax.antt:143`](/rattle/logic/semantics/language/src/Syntax.antt#L143) and `rattle/compiler/mir/src/operator.rt`, defining its synchronization semantics soundly in `rattle/logic/semantics/machine/` and `rattle/logic/checker/` (atomicity without happens-before release/acquire ownership transfer — zero new axioms, preserving data-race freedom).
  - Verify `rattle/compiler/backend/refinement/` accepts `relaxed` cleanly under `x86-model`'s x86-TSO memory model (where x86-64 `mov` / `lock` instructions already provide stronger ordering than `Relaxed`, so x86-64 lowering is both fast and trivially sound).
  - Wire `Ordering::Relaxed` in [`rattle/library/core/src/sync/atomic.rt:17`](/rattle/library/core/src/sync/atomic.rt#L17) (and `plain.rt` / `updates.rt`) to MIR `relaxed` and update [`rattle/docs/REFERENCE.md:463`](/rattle/docs/REFERENCE.md#L463) and `rattle/library/core/README.md`.
- **Bootstrap migration & verification:**
  - Document and verify any bootstrap migration step in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if `library/core` emits new MIR `relaxed` intrinsics before stage 1.
  - Add AnTT machine tests verifying `relaxed` cannot smuggle non-atomic happens-before proofs (negative soundness test) while allowing atomic counters/flags, plus litmus tests for `Relaxed` paired with `fence(Acquire)`/`fence(Release)`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Lower core::sync::atomic bitwise and min/max fetches directly to MIR atomic RMWs](/quest/m2/direct-atomic-rmws.md) - sibling `m2` atomic RMW quest split for parallel execution
- [mir2llvm & mir2rs: lower new Rattle MIR ops (codec SIMD, AES/SHA-512, zeroize_bytes, Relaxed/RMW atomics)](https://github.com/kixel-ai/rattle2/issues/596) - companion `rattle2` lowering of `Relaxed` (`monotonic`, with each load kept ahead of later stores on AArch64, since the model has no load buffering) and acquire/release fences

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `logic/semantics` + `library/core..std` + `//compiler:proved` require x86-64 Linux
