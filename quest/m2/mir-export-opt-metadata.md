# [M] Export proved noalias, inbounds provenance, and pre-scalarized MIR for mir2llvm

## Goal

Export formally sound compiler optimization facts alongside Rattle MIR—whole-call `noalias` parameter flags derived strictly from proved separation-logic disjoint ownership (or a formal MIR aliasing rule), proven `inbounds` pointer-offset provenance, and an opt-in pre-scalarized MIR export mode running `rattle/compiler/backend/passes/optimize` (`promote`/`split`)—so `kixel-ai/rattle2`'s `mir2llvm` backend can replace opaque `[N x i8]` allocas and emit optimal LLVM IR closing its 8%–39% runtime gap vs Rattle O3, without altering any proved theorem or verdict.

Non-goals: emitting unproved borrowck `noalias` guesses that unsafe callers can violate, weakening or bypassing Rattle's MIR proving pipeline (verdicts continue to check unoptimized source MIR), adding new O3 x86-64 backend passes, or editing `mir2llvm` itself (tracked in [`kixel-ai/rattle2#595`](https://github.com/kixel-ai/rattle2/issues/595)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ export sound aliasing, `inbounds` provenance, and optional pre-scalarized MIR from `kixel-ai/rattle` paired with [`kixel-ai/rattle2#595`](https://github.com/kixel-ai/rattle2/issues/595) to make LLVM-first builds strictly beat Rattle O3 across `moq`, `kodecs`, and `klaw`.

- **Sound `noalias` & proven `inbounds` metadata (`rattle/logic/semantics/`, `rattle/compiler/proving/`, `rattle/compiler/mir/`, `rattle/compiler/encoding/`):**
  - Note [`rattle/logic/semantics/README.md:68`](/rattle/logic/semantics/README.md#L68): *"There is no aliasing model, so references are just pointers that aren't null"*, and borrow-checking a callee alone says nothing about `unsafe` callers passing overlapping `&mut` pointers.
  - Therefore derive `noalias` parameter flags **strictly from proved separation-logic disjoint ownership in the callee's proved contract** (where separating conjunction guarantees disjoint footprints across every caller, including `unsafe` callers)—or add an explicit MIR aliasing rule first—and make the exporter **strictly refuse/omit `noalias`** whenever neither condition holds (including around `UnsafeCell`, `Pin`, raw pointers, unproved/unsafe functions, and zero-sized types).
  - Mark pointer-offset / slice-indexing operations whose bounds are statically proven within an allocation as `inbounds` in an additive, versioned metadata sidecar (or optional MIR export fields) so existing MIR consumers and proved theorems remain byte-identical when metadata is omitted.
- **Optional pre-scalarized MIR export ([`rattle/compiler/backend/passes/optimize/src/passes/promote.rt`](/rattle/compiler/backend/passes/optimize/src/passes/promote.rt), [`split.rt`](/rattle/compiler/backend/passes/optimize/src/passes/split.rt), `rattle/compiler/cli/rattle/`):**
  - Add an opt-in CLI flag (e.g. `--export-optimized-mir` or `--mir-opt=scalarize`) that runs the MIR-to-MIR `promote` and `split` scalarization passes from `rattle/compiler/backend/passes/optimize/` on MIR before serializing for external codegen (`mir2llvm`), replacing opaque byte-array aggregate locals with scalar SSA-friendly locals while keeping default MIR export and theorem proving completely unchanged.
  - Confirm the exported pre-scalarized MIR round-trips cleanly through `rattle/compiler/encoding/` and matches the unoptimized MIR in the MIR interpreter on `library/core..std` and `rattle2` benchmark kernels.
- **Verification & bootstrap:**
  - Add unit, negative-soundness, and differential tests: confirm an unsafe caller passing aliased pointers cannot obtain a `noalias` hint unless separation-logic ownership rules out aliasing, verify `noalias` exclusion for `UnsafeCell`/raw-pointer parameters, verify `inbounds` on slice/field offsets vs raw pointer arithmetic, and verify interpreter equivalence between plain and pre-scalarized exported MIR.
  - Document the additive MIR metadata format, soundness derivation rule, and CLI flag in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) and [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [mir2llvm: close 8%-39% runtime gap vs Rattle O3 (allocator, LTO, MIR metadata, AVX2 codegen)](https://github.com/kixel-ai/rattle2/issues/595) - companion `rattle2` consumer of exported `noalias`, `inbounds`, and pre-scalarized MIR

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, running MIR equivalence tests, and proving `//compiler:proved` and `//compiler:verdicts` require x86-64 Linux
