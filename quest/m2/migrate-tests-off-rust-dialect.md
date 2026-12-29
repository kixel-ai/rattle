# [M] Migrate test suites off Rust dialect and .rs files to native .rt

## Goal

Mechanically migrate all non-`tests/dialect/` test suites under `rattle/tests/` and `rattle/reference/tests/` off `#![dialect(Rust)]` and `.rs` sources into native Rattle `.rt` files (~445 `#![dialect(Rust)]` files and ~240 `.rs` files across `tests/{library,language,first_programs,errors,programs,arrays,expansion,files,ffi,unproved,random,prover,deep,runner}` and `reference/tests/`), unblocking full deletion of `#![dialect(Rust)]` from the compiler and standard library.

Non-goals: deleting `rattle/tests/dialect/`, removing `Dialect::Rust` from `rattle/compiler/`, or deleting `lang/rust` from `library/{core,alloc,std}` (owned by [`/quest/m4/delete-rust-dialect-and-lang-rust.md`](/quest/m4/delete-rust-dialect-and-lang-rust.md)), or migrating `rattle/compiler/`, `rattle/bazel/harness/`, `rattle/tools/`, and `rattle/examples/` (owned in parallel by [`/quest/m2/migrate-compiler-tools-examples-off-rust-dialect.md`](/quest/m2/migrate-compiler-tools-examples-off-rust-dialect.md)).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ overturn the Dec 28 scope cut that left ~713 `#![dialect(Rust)]` and ~441 `.rs` files in place, splitting full migration into two parallel `[M]` quests ahead of compiler/stdlib deletion so we shrink the trusted frontend TCB permanently (rejected: keeping `#![dialect(Rust)]` indefinitely to avoid test-file migration churn).

- **Migrate `rattle/tests/` non-dialect suites (excluding `rattle/tests/dialect/`) and symlinked `rattle/third_party` test sources:**
  - Rename `.rs` test sources to `.rt` (updating their `BUILD.bazel` `srcs`/`root` references) and remove `#![dialect(Rust)]` and `lang::rust` imports across `rattle/tests/{library,language,first_programs,errors,programs,arrays,expansion,files,ffi,unproved,random,prover,deep,runner}/`, including the symlinked `rattle/third_party/` test targets (`first_programs/generic_search_tree`, `language/families/app`, `language/families/lending`, and `library/hashers`).
  - Replace dialect-implicit behaviors with explicit native `.rt` equivalents (`#[derive(Drop)]`, native `Eq`/`Ord`/`Hash` traits, `MaybeNan<f64>` / explicit float ops, checked/wrapping arithmetic, and native `std::collections`). Preserve every test's semantic coverage and expected stdout/error behavior.
  - Port `rattle/tests/random/support.rt` **and** the topic generators in `rattle/tests/random/src/topics/` off `#![dialect(Rust)]` into native `.rt` (preserving `// twin:` `rustc` comparisons so [`/quest/m2/frontend-backend-differential-oracles-and-recheck.md`](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) works on pure native `.rt` in either landing order).
  - Keep `rattle/tests/dialect/` untouched in this quest so `Dialect::Rust` remains tested until [`/quest/m4/delete-rust-dialect-and-lang-rust.md`](/quest/m4/delete-rust-dialect-and-lang-rust.md) removes the feature.
- **Migrate `rattle/reference/tests/`:**
  - Migrate the 16 `#![dialect(Rust)]` test files under `rattle/reference/tests/` to native `.rt` and confirm `reference-check` stays green.
- **Verification:**
  - Confirm `rg -L -l 'dialect\(Rust\)' rattle/tests rattle/reference/tests --glob '!rattle/tests/dialect/**'` (following symlinks into `rattle/third_party/`) and `find -L rattle/tests rattle/reference/tests -path 'rattle/tests/dialect' -prune -o -name '*.rs' -print` return zero hits (excluding genuine `rustc`-compiled FFI `.rs` fixtures under `rattle/tests/ffi/`).
  - Run `bazel test //tests/...` (excluding `//tests/dialect/...` only if unchanged, or full `//tests/...`), `quest test --tier pr` (`reference-check`), and verify zero `rattle/build/rattle` rebuild is needed.

## Related

- [Migrate production interpreter and stdlib modules off Rust dialect](/quest/m4/migrate-off-rust-dialect.md) - open PR `#85` handles the 5 production interpreter/stdlib modules
- [Migrate compiler tests, Bazel harnesses, tools, and examples off Rust dialect](/quest/m2/migrate-compiler-tools-examples-off-rust-dialect.md) - parallel sibling migration quest covering `compiler/`, `bazel/harness/`, `tools/`, and `examples/`
- [Delete Rust dialect and lang/rust from compiler, reference, and stdlib](/quest/m4/delete-rust-dialect-and-lang-rust.md) - downstream deletion quest blocked on this migration

## Hosts

- linux
- x86_64 - runs `bazel test //tests/...` and `reference-check`
