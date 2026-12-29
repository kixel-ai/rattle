# [M] Delete Rust dialect and lang/rust from compiler, reference, and stdlib

## Goal

Permanently delete `#![dialect(Rust)]` (`Dialect::Rust`), `rattle/library/{core,alloc,std}/src/lang/rust*`, `rattle/tests/dialect/`, and all Rust-dialect resolver/typechecker/reference code paths so Rattle's trusted frontend compiles native `.rt` only — shrinking the frontend TCB and removing a prerequisite blocker for formalizing surface-to-MIR semantics.

Non-goals: preserving backward compatibility with `#![dialect(Rust)]` or `.rs` Rattle source files (explicit anti-goal in [`VISION.md`](/VISION.md)), or starting formal surface-to-MIR verification in this quest (follow-up after this deletion lands).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ delete `#![dialect(Rust)]` and `lang/rust` completely once all three migration prerequisites land, permanently shrinking the trusted frontend and stdlib surface (rejected: keeping `#![dialect(Rust)]` and `lang/rust` in the compiler after migrating production modules).

- **Decouple remaining native-Rattle references to `lang::rust` (`rattle/library/{core,alloc,std}/`):**
  - Move any genuinely needed native-Rattle items currently re-exported from `lang::rust` directly into native modules (e.g. `BorrowMut`/`BorrowMutSlice` in `rattle/library/std/src/borrow.rt:10`, scoped threads in `lang::rust::thread` if referenced by native stdlib/examples, and `rattle/library/std/src/targets.rt:8`).
  - Delete all `core::lang::rust::loose_*!` macro invocations and `LooseEq`/`LooseHash`/`LooseOrd`/`LoosePartialEq`/`LoosePartialOrd` compatibility impls across `rattle/library/{core,alloc,std,third_party}/`, plus delete `rattle/library/{core,alloc,std}/src/lang/rust*` and `rattle/library/third_party/**/lang/rust/**`.
- **Delete `Dialect::Rust` from compiler and reference frontend ([`rattle/compiler/resolve/src/collect/options.rt:59-80`](/rattle/compiler/resolve/src/collect/options.rt#L59-L80), [`rattle/compiler/resolve/src/names/loose.rt`](/rattle/compiler/resolve/src/names/loose.rt), [`rattle/compiler/types/src/settings.rt:29`](/rattle/compiler/types/src/settings.rt#L29)):**
  - Remove `Dialect::Rust` (and reject `#![dialect(...)]` or emit an explicit parse/resolve error if a removed dialect attribute is written), delete `rattle/compiler/resolve/src/names/loose.rt` and `std::lang::rust::*` special-casing in `rattle/compiler/resolve/src/definitions/{paths,members}.rt` and `definitions.rt:557`, remove `.rs` extension dialect auto-selection, and strip Rust-dialect paths from `rattle/reference/src/`.
  - Delete `rattle/tests/dialect/` and update [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md), and [`rattle/README.md`](/rattle/README.md) to remove Rust-dialect documentation.
- **Verification & bootstrap:**
  - Confirm `rg -n 'Dialect::Rust|dialect\(Rust\)|lang::rust' rattle/` returns zero hits outside historical docs/changelogs.
  - Check pre-PR seed bootstrap compatibility (documenting any migration step in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md)), rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` confirming byte-identical stages 4 and 5 on `x86_64-linux`, and pass `quest test --tier gate` (`reference-check`, `rattle-proofs`: `//library/core..std`, `//compiler:proved`, `//compiler:verdicts`) plus `//compiler:runs` and `//tests/...` with zero new axioms.

## Required

- [Migrate production interpreter and stdlib modules off Rust dialect](/quest/m4/migrate-off-rust-dialect.md) - PR `#85` migrates the 5 production interpreter/stdlib modules
- [Migrate test suites off Rust dialect and .rs files to native .rt](/quest/m2/migrate-tests-off-rust-dialect.md) - migrates `rattle/tests/` and `rattle/reference/tests/` off `#![dialect(Rust)]`
- [Migrate compiler tests, Bazel harnesses, tools, and examples off Rust dialect](/quest/m2/migrate-compiler-tools-examples-off-rust-dialect.md) - migrates compiler tests, Bazel harnesses, tools, and examples off `#![dialect(Rust)]`

## Related

- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - complementary frontend soundness hardening

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` (stages 4 == 5) and proves `library/core..std`, `//compiler:proved`, `//compiler:verdicts`, and `//tests/...`
