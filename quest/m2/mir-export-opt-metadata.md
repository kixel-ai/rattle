# [M] Export borrowck noalias, inbounds provenance, and pre-scalarized MIR for mir2llvm

## Goal

Export verified compiler optimization facts alongside Rattle MIR—whole-call borrowck `noalias` parameter flags, proven `inbounds` pointer-offset provenance, and an opt-in pre-scalarized MIR export mode running `passes/optimize` (`promote`/`split`)—so `kixel-ai/rattle2`'s `mir2llvm` backend can replace opaque `[N x i8]` allocas and emit optimal LLVM IR closing its 8%–39% runtime gap vs Rattle O3, without altering any proved theorem or verdict.

Non-goals: weakening or bypassing Rattle's MIR proving pipeline (verdicts continue to check unoptimized source MIR), adding new O3 x86-64 backend passes, or editing `mir2llvm` itself (tracked in [`kixel-ai/rattle2#595`](https://github.com/kixel-ai/rattle2/issues/595)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ export borrowck aliasing, `inbounds` provenance, and optional pre-scalarized MIR from `kixel-ai/rattle` paired with [`kixel-ai/rattle2#595`](https://github.com/kixel-ai/rattle2/issues/595) to make LLVM-first builds strictly beat Rattle O3 across `moq`, `kodecs`, and `klaw`.

- **Whole-call `noalias` & proven `inbounds` metadata (`rattle/compiler/borrowck/`, `rattle/compiler/mir/`, `rattle/compiler/encoding/`):**
  - Extract sound per-parameter non-aliasing facts already established by borrow checking (`&mut T` unique references and non-`UnsafeCell` `&T` shared references under `rattle/compiler/borrowck/src/`) as an additive, versioned metadata sidecar (or optional MIR export fields) so existing MIR consumers and proved theorems remain byte-identical when metadata is omitted.
  - Mark pointer-offset / slice-indexing operations whose bounds are statically guaranteed within an allocation as `inbounds` in exported optimization hints (soundly restricting to non-wrapping offsets where provenance is preserved).
  - Prove or formally justify the soundness condition of each exported hint against Rattle's MIR semantics (`rattle/logic/semantics/`) so `mir2llvm` never receives an unsound LLVM `noalias`/`inbounds` attribute (especially around `UnsafeCell`, `Pin`, raw pointers, and zero-sized types).
- **Optional pre-scalarized MIR export (`rattle/compiler/backend/codegen/optimizing/passes/src/middle.rt`, `rattle/compiler/cli/rattle/`):**
  - Add an opt-in CLI flag (e.g. `--export-optimized-mir` or `--mir-opt=scalarize`) that runs the already-proved `promote`/`split` scalarization passes from `rattle/compiler/backend/codegen/optimizing/passes/` on MIR before serializing for external codegen (`mir2llvm`), replacing opaque byte-array aggregate locals with scalar SSA-friendly locals while keeping default MIR export and theorem proving completely unchanged.
  - Confirm the exported pre-scalarized MIR round-trips cleanly through `rattle/compiler/encoding/` and matches the unoptimized MIR in the MIR interpreter on `library/core..std` and `rattle2` benchmark kernels.
- **Verification & bootstrap:**
  - Add unit and differential tests covering `noalias` exclusion for `UnsafeCell`/raw-pointer parameters, `inbounds` on slice/field offsets vs raw pointer arithmetic, and interpreter equivalence between plain and pre-scalarized exported MIR.
  - Document the additive MIR metadata format and CLI flag in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [mir2llvm: close 8%-39% runtime gap vs Rattle O3 (allocator, LTO, MIR metadata, AVX2 codegen)](https://github.com/kixel-ai/rattle2/issues/595) - companion `rattle2` consumer of exported `noalias`, `inbounds`, and pre-scalarized MIR

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, running MIR equivalence tests, and proving `//compiler:proved` and `//compiler:verdicts` require x86-64 Linux
