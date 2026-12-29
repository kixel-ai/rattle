# [M] Support +=, by-value Copy patterns, and Debug/PartialEq derives on packed scalar fields

## Goal

Extend PR `#30`'s proved `#[repr(packed)]` / `#[repr(packed(N))]` scalar-field support ([`/quest/m4/native-ffi-layout-and-parser-fixes.md`](/quest/m4/native-ffi-layout-and-parser-fixes.md)) with frontend/type-checker copy-before-use lowering for compound assignment (`+=`, `-=`, etc.), by-value `Copy` pattern bindings (`let P { k, .. } = p`), and standard derives (`Debug`, `PartialEq`) on packed structs whose fields are supported packed scalars—while keeping misaligned borrows and unmodeled unaligned MIR types refused, with zero MIR/logic semantics changes and zero new axioms.

Non-goals (Tier B explicitly deferred until a concrete caller proves `[u8; N]` + `from_ne_bytes` is insufficient): under-aligned pointers or references (provenance and validity), `char`, arrays or nested structs via MIR unaligned loads/stores, generic packed structs whose layout depends on a type parameter, and passing packed structs by value across FFI.

## Plan

Decided 2026-12-28 (maintainer, `/quest-import`): ✅ plan narrowed Tier A (`+=` compound assignment, by-value `Copy` pattern bindings, and `Debug`/`PartialEq` derives via copy-before-use lowering) gated on `/quest/m4/native-ffi-layout-and-parser-fixes.md` (PR `#30`), deferring Tier B until a concrete caller proves `[u8; N]` + `from_ne_bytes` is insufficient (rejected: closing `#43` as premature; planning full Tier A + Tier B scope now).

- **Prerequisite:**
  - Builds on PR `#30`'s proved `#[repr(packed)]` / `Moved<T, E, K>` scalar-field representation and layout-refinement proofs from [`/quest/m4/native-ffi-layout-and-parser-fixes.md`](/quest/m4/native-ffi-layout-and-parser-fixes.md) (tracked in `## Required`; dropped automatically once PR `#30` lands).
- **Tier A frontend/type-checker copy-before-use lowering (zero MIR/logic semantics changes):**
  - **Compound assignment (`p.k += 1`, `-=`, `*=`, etc.):** Lower compound assignments on under-aligned packed scalar fields via copy-out, operation, and write-back (preserving base-place and RHS evaluation order) without forming `&mut p.k`.
  - **By-value `Copy` pattern bindings (`let P { k, .. } = p`, `match p { P { k, .. } => ... }`):** Lower by-value destructuring of under-aligned `Copy` packed scalar fields by copying into the bound local without borrowing the field, while continuing to refuse `ref` / `ref mut` bindings and reference-destructuring patterns that would create misaligned references.
  - **Standard derives (`Debug`, `PartialEq`):** Lower derived `Debug` and `PartialEq` impls on `#[repr(packed)]` structs whose fields are PR `#30`'s supported packed scalars by copying each under-aligned field into a temporary local before borrowing the temporary, preserving refusals for unsupported field types.
- **Refusal preservation, tests, and docs:**
  - Preserve all misaligned-reference refusals (`&p.k`, `&mut p.k`, `ref` patterns) and all Tier B refusals (under-aligned pointers/refs, `char`, arrays/nested structs, generic packed structs, by-value packed FFI).
  - Add positive proving/execution regression tests for `+=`, by-value `Copy` patterns, and `Debug`/`PartialEq` derives, and update dialect/error refusal tests (`unaligned.rs`, `unfit_layouts.rs` from PR `#30`) so every preserved refusal stays covered.
  - Update [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md#L275-L284) and [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) for the newly supported packed-field operations.
- **Verification:**
  - Per `AGENTS.md`: rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux` and documenting any bootstrap migration in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if `library/core` uses new frontend features).
  - Run `reference-check`, `rattle-library-proofs` (`library/core..std`), and `rattle-compiler-proofs` (`//compiler:proved`, `//compiler:verdicts`) on `x86_64-linux` with zero new axioms.

## Required

- [Add proved repr(C)/packed layouts, include_bytes!, and native .rt parser fixes](/quest/m4/native-ffi-layout-and-parser-fixes.md) - PR `#30` introduces `#[repr(packed)]` / `Moved<T, E, K>` scalar fields that Tier A ergonomics extend

## Closes

- [#43](https://github.com/kixel-ai/rattle/issues/43)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
