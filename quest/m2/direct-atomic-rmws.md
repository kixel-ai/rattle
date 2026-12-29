# [M] Lower core::sync::atomic bitwise and min/max fetches directly to MIR atomic RMWs

## Goal

Lower `core::sync::atomic`'s `fetch_and`, `fetch_or`, `fetch_xor`, `fetch_nand`, `fetch_min`, and `fetch_max` across `AtomicU8..U64`, `AtomicI8..I64`, `AtomicUsize`, `AtomicIsize`, and `AtomicBool` (bitwise ops) directly to MIR's already-modeled `Intrinsic::Fetch` operations instead of compare-exchange retry loops in [`rattle/library/third_party/rust/core/src/sync/atomic/updates.rt`](/rattle/library/third_party/rust/core/src/sync/atomic/updates.rt#L130-L223), unlocking direct LLVM `atomicrmw` lowering in `kixel-ai/rattle2`'s `mir2llvm` and eliminating redundant CAS loops on `x86_64`, with zero new axioms.

Non-goals: weakening `Ordering::Relaxed` to `monotonic` or changing `fence` semantics (owned by [`/quest/m2/relaxed-atomics-and-direct-rmw.md`](/quest/m2/relaxed-atomics-and-direct-rmw.md)), altering MIR `can_fetch` semantics (already modeled for all six operations), or changing `fetch_update` / `try_update` user-closure CAS loops.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`) and split 2026-12-28 (planning audit, `/quest-plan`): ✅ split direct `core::sync::atomic` RMW lowering into its own parallel `m2` quest so it lands cleanly on top of MIR's existing `Intrinsic::Fetch` model without blocking on the `Ordering::Relaxed` memory-model weakening and codebase-wide caller audit.

- **Existing MIR, interpreter, and backend support (already proved in tree):**
  - [`rattle/logic/semantics/language/src/Syntax.antt:248-257`](/rattle/logic/semantics/language/src/Syntax.antt#L248-L257) (`can_fetch`), [`rattle/compiler/interpreter/src/denotation/intrinsics.rt:46-57`](/rattle/compiler/interpreter/src/denotation/intrinsics.rt#L46-L57), [`rattle/compiler/backend/passes/atomics/pass/src/rewrite.rt:156-160`](/rattle/compiler/backend/passes/atomics/pass/src/rewrite.rt#L156-L160), [`rattle/compiler/backend/codegen/baseline/src/intrinsic.rt:165-182`](/rattle/compiler/backend/codegen/baseline/src/intrinsic.rt#L165-L182), and [`rattle/compiler/backend/codegen/optimizing/lowering/src/intrinsic/atomic.rt:277-282`](/rattle/compiler/backend/codegen/optimizing/lowering/src/intrinsic/atomic.rt#L277-L282) already model and prove `Intrinsic::Fetch` for `BitAnd`, `BitOr`, `BitXor`, `BitNand`, `Min(Strict)`, and `Max(Strict)`.
  - [`rattle/compiler/backend/codegen/quick/src/scalars/retrying.rt:22-24`](/rattle/compiler/backend/codegen/quick/src/scalars/retrying.rt#L22-L24) already lowers `BitAnd`/`BitOr`/`BitXor` (declining cleanly to baseline for the rest, or optionally extending `quick`).
- **Frontend intrinsic lowering (`rattle/compiler/lower/`):**
  - [`rattle/compiler/lower/src/emitter/calls.rt:712-756`](/rattle/compiler/lower/src/emitter/calls.rt#L712-L756) already lowers `fetch_and`, `fetch_or`, and `fetch_xor` (and their `_seq_cst` variants) to `Intrinsic::Fetch`.
  - Add `fetch_nand`, `fetch_min`, and `fetch_max` (plus their `_seq_cst` variants) to `atomic_named` in `calls.rt`, reject `Min`/`Max` on `Bool` in `if_typed` (matching `updates.rt`), and update [`rattle/compiler/lower/specs/Lang.antt`](/rattle/compiler/lower/specs/Lang.antt#L132) and [`rattle/compiler/lower/proofs/Answers/Emitter/Calls.antt`](/rattle/compiler/lower/proofs/Answers/Emitter/Calls.antt#L211).
- **Standard library intrinsics, methods & specs (`rattle/library/core/`):**
  - Declare `fetch_{and,or,xor,nand,min,max}` and `fetch_{and,or,xor,nand,min,max}_seq_cst` in [`rattle/library/core/src/intrinsics.rt`](/rattle/library/core/src/intrinsics.rt#L358-L390).
  - Replace the `retrying!` compare-exchange loops in [`rattle/library/third_party/rust/core/src/sync/atomic/updates.rt:130-223`](/rattle/library/third_party/rust/core/src/sync/atomic/updates.rt#L130-L223) with direct `Intrinsic::Fetch` calls (preserving `#[partial]` where MIR's retrying `fetch` semantics remain partial per [`rattle/logic/semantics/README.md:72`](/rattle/logic/semantics/README.md#L72)), proving contract equivalence across `AtomicU8..U64`, `AtomicI8..I64`, `AtomicUsize`, `AtomicIsize`, and `AtomicBool` (updating [`rattle/library/core/specs/Threads/Atomic.antt`](/rattle/library/core/specs/Threads/Atomic.antt#L35-L85) as needed).
  - Update [`rattle/library/core/README.md:167`](/rattle/library/core/README.md#L167) to reflect direct MIR `fetch` lowering.
- **Bootstrap migration & verification:**
  - Because `fetch_nand`, `fetch_min`, and `fetch_max` are new lowering intrinsics consumed by `library/core`, document and verify the exact bootstrap migration sequence in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) and confirm byte-identical stages 4 and 5 on `x86_64-linux`.
  - Add interpreter and native x86-64 tests covering all six direct `fetch_*` operations across signed, unsigned, and `bool` atomics (and `SeqCst` vs default ordering), plus MIR-export assertions confirming `Intrinsic::Fetch` is emitted directly without an explicit CAS loop.
  - Prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Weaken Ordering::Relaxed to true relaxed semantics and give fences real semantics](/quest/m2/relaxed-atomics-and-direct-rmw.md) - sibling `m2` atomic quest split for parallel execution
- [mir2llvm & mir2rs: lower new Rattle MIR ops (codec SIMD, AES/SHA-512, zeroize_bytes, Relaxed/RMW atomics)](https://github.com/kixel-ai/rattle2/issues/596) - companion `rattle2` direct `atomicrmw` lowering
- [Spike retiring codegen/quick and passes/quick-specialize](/quest/m2/spike-retire-quick-backend.md) - touches the same backend surface (`codegen/quick/src/scalars/retrying.rt`)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
