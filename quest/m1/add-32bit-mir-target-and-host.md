# [M] Add 32-bit BuildTarget and Host model for proven 32-bit MIR verdicts

## Goal

Add a 32-bit target/host model (`BuildTarget` in [`rattle/compiler/driver/src/outputs.rt`](/rattle/compiler/driver/src/outputs.rt#L44), a 32-bit `Host` in `rattle/logic/`, and CLI target selection) so `rattle` can produce proven 32-bit MIR verdicts for `core..std` and downstream crates consumed by `rattle2`'s `mir2rs` and `mir2llvm` (`wasm32`, `armv7`), removing the need for runtime `.strict` checked arithmetic on 32-bit targets.

Non-goals: adding a verified 32-bit native ISA codegen backend inside `rattle/compiler/backend` (only 32-bit MIR checking/proving and MIR export are in scope; `mir2llvm`/`mir2rs` handle 32-bit codegen).

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#11`](https://github.com/kixel-ai/rattle/issues/11)): ✅ land this 32-bit target/host quest in `m1` right after [`/quest/m1/unblock-32bit-stdlib-proofs.md`](/quest/m1/unblock-32bit-stdlib-proofs.md) so `kixel-ai/rattle` directly produces 32-bit MIR verdicts without maintaining external `stdlib32` workarounds.

- **32-bit `Host` & target specification (`rattle/logic/`):**
  - Define a 32-bit `Host` alongside [`rattle/logic/linux/host/src/Host.antt`](/rattle/logic/linux/host/src/Host.antt) specifying 32-bit pointers (`bits32`) plus the explicit 64-bit atomic capability premise introduced by `/quest/m1/unblock-32bit-stdlib-proofs.md`, matching `wasm32` / `armv7` semantics.
  - Align x86-64-hardcoded 16-byte Linux syscall headers in [`rattle/library/std/src/os/linux.rt`](/rattle/library/std/src/os/linux.rt) (`FilterHeader` for `setsockopt_attach_reuseport_cbpf` and `AttributeHeader` for `getxattrat`/`setxattrat`, currently coupled to `eqb header_size 16` in `rattle/logic/linux/calls/src/{Filters,Attributes}.antt`) with the 32-bit `Host` model (using `size_of::<FilterHeader>()` / explicit `__aligned_u64` `xattr_args` layout or target-gating 64-bit-only wrappers) so `library/std` proves cleanly under 32-bit targets.
- **Compiler target plumbing (`rattle/compiler/driver/`, `rattle/compiler/cli/`, `rattle/compiler/resolve/`):**
  - Replace the hardcoded `const TARGET: BuildTarget = BuildTarget::X64Linux;` in [`rattle/compiler/driver/src/outputs.rt`](/rattle/compiler/driver/src/outputs.rt#L44) with configurable target selection (defaulting to `X64Linux` so all existing CLI/Bazel invocations remain unchanged).
  - Make every `target_*` key of `has_value` in [`rattle/compiler/syntax/expand/src/conditions.rt:148`](/rattle/compiler/syntax/expand/src/conditions.rt#L148) (all hardcoded to x86-64 Linux) follow the selected target, and pass the target through to `theorem`. That includes `target_pointer_width`, which gates the `word64`/`word32` modules of 32-bit `core`, and `target_family`, `target_env`, `target_abi` and `target_has_atomic`, as well as the three keys the reference covers (`target_arch`, `target_os`, `target_vendor`; `xymoxy/rattle` commit `690c9855`, Apache-2.0).
  - Support proving and exporting 32-bit MIR (`rattle mir` / theorem / typing steps) while explicitly refusing native x86-64 executable emission (`object`/`link`/verdict binary) for the 32-bit target.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Prove `library/{core,os,access,heap,global,alloc,std}` under the new 32-bit target AND re-prove 64-bit `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Add a regression test crate proving a small arithmetic/indexing module under the 32-bit target and checking that 32-bit `usize` overflow obligations are genuinely enforced (e.g., a proof relying on `usize::BITS == 64` is rejected under the 32-bit target).

## Required

- [Fix 32-bit `core`, `alloc`, `heap`, and `std` proof blockers](/quest/m1/unblock-32bit-stdlib-proofs.md)

## Closes

- [#11](https://github.com/kixel-ai/rattle/issues/11)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, proving 32-bit and 64-bit `core..std`, and running `//compiler:proved` require x86-64 Linux
