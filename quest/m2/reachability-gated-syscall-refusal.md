# [S] Classify reached unmodeled host-syscall relocations as Refusal::Unsupported at native x86-64 link

## Goal

Classify missing runtime routines for reached unmodeled MIR host syscalls (`Symbol::Runtime(Runtime::SystemCall(..))`, including specialized copies) after reachability selection as `BuildError::Refused(..., Refusal::Unsupported)` across both fresh and incremental native x86-64 executable links—so libraries like `library/std` can define MIR-only host syscalls (such as `io_uring` or hosted-only OS APIs) that compile cleanly under `object --baseline` during `./bootstrap.sh` and Bazel builds, while verified and unproved native x86-64 executable links fail loudly with `Refusal::Unsupported` whenever a reached function invokes them.

Non-goals: adding `io_uring` MIR semantics or `std::os::linux::io_uring` wrappers (owned by [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md)), modifying `x86-model/x86-user`, adding unmodeled syscall routines to the verified x86-64 runtime, or breaking `--mir` proving/export for `mir2llvm`.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`) and split 2026-12-28 (planning audit, `/quest-plan`): ✅ split the native x86-64 reachability-gated syscall-refusal prerequisite out of `[L]` [`/quest/m2/linux-io-uring.md`](/quest/m2/linux-io-uring.md) (`## Required` by that quest) so this self-contained backend/linker improvement lands immediately without waiting on MIR asynchronous shared-ring semantics.

- **Current behavior grounded in the codebase:**
  - [`rattle/compiler/backend/codegen/baseline/src/intrinsic.rt:273-275`](/rattle/compiler/backend/codegen/baseline/src/intrinsic.rt#L273-L275) and [`rattle/compiler/backend/codegen/quick/src/scalars/intrinsics.rt:381-384`](/rattle/compiler/backend/codegen/quick/src/scalars/intrinsics.rt#L381-L384) already compile any valid UTF-8 `Intrinsic::SystemCall(call)` into a `Symbol::Runtime(Runtime::SystemCall(routine_id(call.name())))` relocation without failing during `object --baseline` ([`rattle/bazel/rules.bzl:122`](/rattle/bazel/rules.bzl#L122), [`rattle/bootstrap/steps.sh:165`](/rattle/bootstrap/steps.sh#L165), [`rattle/compiler/backend/build/objects/src/emitter.rt:368`](/rattle/compiler/backend/build/objects/src/emitter.rt#L368)).
  - [`rattle/compiler/backend/runtime/src/lib.rt:252-286`](/rattle/compiler/backend/runtime/src/lib.rt#L252-L286) emits runtime routines only for `linux_calls::allowed`, so reaching an unmodeled syscall currently fails inside [`rattle/compiler/backend/link/src/references.rt:105-110`](/rattle/compiler/backend/link/src/references.rt#L105-L110) (`Error::UnknownTarget`) / [`rattle/compiler/backend/link/src/layout.rt:134-147`](/rattle/compiler/backend/link/src/layout.rt#L134-L147) (`Error::Undefined`)—and incremental [`Program::link_shared`](/rattle/compiler/backend/codegen/src/program.rt#L228-L250) currently passes every object to the relinker unpruned (`Nothing is pruned here`), which would let an unreached unmodeled syscall in `library/std` poison unrelated incremental links!
- **Reachability-gated classification across fresh & incremental native links (`rattle/compiler/backend/{codegen,build,link}/`):**
  - After reachability selection on fresh links ([`rattle/compiler/backend/codegen/src/program.rt:87-116`](/rattle/compiler/backend/codegen/src/program.rt#L87-L116), [`rattle/compiler/backend/codegen/src/system_calls.rt`](/rattle/compiler/backend/codegen/src/system_calls.rt), [`rattle/compiler/backend/build/src/steps.rt:130-154`](/rattle/compiler/backend/build/src/steps.rt#L130-L154)), detect any reached `Symbol::Runtime(Runtime::SystemCall(..))` relocation (including inside specialized copies) that lacks a verified runtime routine and return `BuildError::Refused(<caller_or_call_name>, Refusal::Unsupported)` instead of a raw linker symbol error.
  - Ensure incremental links ([`Program::link_shared`](/rattle/compiler/backend/codegen/src/program.rt#L228-L250) / `link::Relinker`) apply the same reachability-gated selection whenever an object contains an unmodeled `Runtime::SystemCall` relocation, so dead `std` functions never break incremental builds while reached unmodeled syscalls fail cleanly with `Refusal::Unsupported`.
  - Keep `IsCompiledFrom` and the verified runtime completely unchanged for programs that only reach modeled `linux_calls`.
- **Verification & bootstrap:**
  - Add backend/linker unit and integration tests using a synthetic unmodeled `Intrinsic::SystemCall` MIR crate proving:
    1. A library crate containing an unreached unmodeled syscall compiles cleanly under `object --baseline` and links into a working native x86-64 executable in both fresh and incremental link modes.
    2. A program reaching that unmodeled syscall (directly and via a specialized generic copy) fails cleanly with `Refusal::Unsupported` in both fresh and incremental link modes.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and verify `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms or unproved modules.

## Related

- [Model Linux io_uring ownership at MIR level and add proven std::os::linux::io_uring wrappers](/quest/m2/linux-io-uring.md) - primary `m2` consumer that requires this quest before adding `io_uring` syscalls to `library/std`
- [Add narrow modeled external-child std::process::Command](https://github.com/kixel-ai/rattle/pull/36) - sibling MIR-only host-syscall consumer that also relies on reachability-gated native-link refusal when taking the hosted-runtime boundary

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
