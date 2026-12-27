# [M] Fix 32-bit core, alloc, heap, and std proof blockers

## Goal

Resolve the concrete 32-bit `usize` proof blockers in `rattle/library/{core,alloc,heap,std}`—`AtomicTypes::wide`, `InnerIsize::MIN`, hardcoded 64-bit `usize::BITS` / byte conversions, and `heap` layout field-order proofs—while keeping all existing 64-bit `x86_64-linux` library and compiler proofs green with zero new axioms or unproved modules.

Non-goals: adding the 32-bit `BuildTarget` / `Host` model or CLI target flag (owned by [`/quest/m1/add-32bit-mir-target-and-host.md`](/quest/m1/add-32bit-mir-target-and-host.md), which closes `#11`), or adding a verified 32-bit native ISA backend.

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#11`](https://github.com/kixel-ai/rattle/issues/11)): ✅ split `#11` into two `[M]` quests in `m1`—this stdlib/prover-blocker quest first, followed by the 32-bit `BuildTarget`/`Host` quest (rejected: deferring `#11` to `m2`; closing `#11` to keep runtime `.strict` checked arithmetic on `wasm32`/`armv7`).

- **`AtomicTypes::wide` (`rattle/library/core/specs/Lemmas/Threads/AtomicTypes.antt:102-109`):**
  - Replace the `Has64BitPointers the_host` premise on `wide` / `a_u64` / `an_i64` with an explicit 64-bit atomic target-capability premise (satisfied by `x86_64`, `wasm32`, and `armv7`) so 64-bit atomics do not require 64-bit pointers.
- **`InnerIsize::MIN` prover fix (`rattle/library/core/src/num/nonzero.rt:191-196`):**
  - Investigate and fix why proof generation fails with `"can't generate a proof yet"` on a static initialized with negative 32-bit `isize::MIN` (updating `compiler/proving/proof-terms` or `core`'s `NonZero` spec/proof cleanly without weakening contracts).
- **Target-width `usize::BITS` and byte conversions (`rattle/library/core/src/num/bits.rt:178-194`):**
  - Remove the hardcoded `usize::BITS = 64` assumption and gate or parameterize `usize::from_le_bytes` / `usize::to_le_bytes` by pointer width (`[u8; 4]` on 32-bit targets, `[u8; 8]` on 64-bit targets, or via `cfg(target_pointer_width = ...)` matching Rust `core`) so contracts remain exact on both 32-bit and 64-bit targets.
- **`heap` 32-bit field-order proofs (`rattle/library/heap/proofs/Laws/Shapes.antt`, `rattle/library/heap/proofs/Shared.antt`):**
  - Generalize the two 64-bit field-order layout assumptions in `heap`'s proofs so they hold for both 32-bit and 64-bit pointer sizes.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` if any compiler/prover file (`proof-terms`) or `rattle/logic/` file changed, and confirm byte-identical stages 4 and 5 on `x86_64-linux`.
  - Re-prove `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Unblock 32-bit core/alloc/std proofs (AtomicTypes::wide, InnerIsize::MIN, target-width usize::BITS)](https://github.com/kixel-ai/rattle/issues/11) - part 1 of 2; [`/quest/m1/add-32bit-mir-target-and-host.md`](/quest/m1/add-32bit-mir-target-and-host.md) owns `Closes`
- [Add 32-bit BuildTarget and Host model for proven 32-bit MIR verdicts](/quest/m1/add-32bit-mir-target-and-host.md) - consumes these fixes to emit proven 32-bit MIR verdicts

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std` + `//compiler:proved` require x86-64 Linux
