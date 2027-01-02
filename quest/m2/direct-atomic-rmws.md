# [M] Lower core::sync::atomic bitwise and min/max fetches directly to MIR atomic RMWs

## Goal

Give `fetch_and`, `fetch_nand`, `fetch_or`, `fetch_xor`, `fetch_min` and `fetch_max` in [`updates.rt`](/rattle/library/third_party/rust/core/src/sync/atomic/updates.rt) the `_relaxed` intrinsics that PR `#56` adds, so that a `Relaxed` one is a relaxed MIR `fetch`, with zero new axioms. PR `#119` already makes each of them one MIR `fetch` for `SeqCst` and for every other ordering.

Non-goals: new x86-64 `LOCK` instructions or changes to `LockedOp`, changes to MIR's `can_fetch`, and changes to `fetch_update` or `try_update`.

## Plan

Decided 2026-12-29 (coordinator): ✅ PR `#119` waits as a draft until PR `#56` lands, then merges `main` and adds the `_relaxed` variants before review (rejected: landing `#119` first, since both change the same files).

- Merge `main`. Expect conflicts in [`reference/src/Encoding/Lang.antt`](/rattle/reference/src/Encoding/Lang.antt) and in core's [`proofs/Concurrency/Atomic/`](/rattle/library/core/proofs/Concurrency/Atomic), which PR `#56` also changes.
- **First commit:** teach both front ends and the stage-1 backend `fetch_{and,nand,or,xor,min,max}_relaxed`, as `ddbdf40f0` does for the other orderings: [`intrinsic.rt`](/rattle/compiler/resolve/src/headers/intrinsic.rt), [`calls.rt`](/rattle/compiler/lower/src/emitter/calls.rt) with its spec and proof, the reference's `Lang.antt`, and [`bootstrap/backend`](/rattle/bootstrap/backend/src/Statements/Atomics.antt) with its proof.
- **Second commit:** declare them in [`intrinsics.rt`](/rattle/library/core/src/intrinsics.rt), add their arm to the `fetches!` macro, and extend `Fetches.antt`, `Retries.antt` and `Fetching.antt` to the third ordering.
- **Verification:** `fetches_test` and `direct_test` in [`tests/library/threads`](/rattle/tests/library/threads) with the relaxed ordering added to `direct`; a seeded bootstrap through each migration commit with byte-identical stages 4 and 5, and its row in [`bootstrap/README.md`](/rattle/bootstrap/README.md); `reference-check`; `antt check rattle/bootstrap/proof`; and `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved` and `//compiler:verdicts` with zero new axioms or unproved modules.
- PR `#119` has to land as a merge commit, since the bootstrap goes through `ddbdf40f0`.

## Required

- [Weaken Ordering::Relaxed to true relaxed semantics and give fences real semantics](/quest/m2/relaxed-atomics-and-direct-rmw.md) - ready PR `#56` adds `_relaxed` atomic intrinsic variants and updates the same 9 files; PR `#119` waits for it

## Related

- [mir2llvm & mir2rs: lower new Rattle MIR ops (codec SIMD, AES/SHA-512, zeroize_bytes, Relaxed/RMW atomics)](https://github.com/kixel-ai/rattle2/issues/596) - companion `rattle2` direct `atomicrmw` lowering
- [Spike retiring codegen/quick and passes/quick-specialize](/quest/m1/spike-retire-quick-backend.md) - touches the same backend surface (`codegen/quick/src/scalars/retrying.rt`)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
