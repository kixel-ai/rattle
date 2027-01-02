# [S] Decouple C-only cc_deps in rattle/bazel/foreign.bzl from rules_rust

## Goal

Stop routing pure-C `cc_deps` targets (`rattle_library`, `rattle_binary`, `rattle_exports`, `rattle_join` where `rust_deps == None` across the transitive dependency graph) through `@rules_rust` (`rust_library`, `rust_binary`, `rust_static_library`) in [`rattle/bazel/foreign.bzl`](/rattle/bazel/foreign.bzl), linking C-only FFI images directly via `@rules_cc` (`cc_binary` / `cc_library` over `imports.o` + `cc_deps`) so C FFI binaries drop megabytes of unverified Rust stdlib today and no longer depend on `@rules_rust` when `extern "Rust"` is later retired.

Non-goals: removing `extern "Rust"` or `rust_deps` yet (owned by [`/quest/m4/zero-rust/delete-extern-rust-and-rust-ffi-tests.md`](/quest/m4/zero-rust/delete-extern-rust-and-rust-ffi-tests.md) after `rattle/compiler/antt` drops `antt-facade`), or changing `rattle`'s `extern "C"` ABI.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; fixed `rust_deps != None` discriminator after PR `#247` round-1 review): ✅ split pure-C linking (`cc_deps != None` and `rust_deps == None`) off `@rules_rust` immediately in Wave 0 while keeping `rust_deps != None` targets (including `rust_deps = []` targets such as `//tests/ffi/library`, `//tests/ffi/verdict`, and `//tests/programs/assuming` that import Rust `std` items like `u64::isqrt`) on the Rust shim path until `extern "Rust"` is retired (rejected: keying on non-empty `rust_deps`, which breaks `rust_deps = []` targets; keeping `rules_rust` coupled to C FFI until the final purge).

- **1. Split C-only vs Rust-carrying foreign info in [`rattle/bazel/foreign.bzl`](/rattle/bazel/foreign.bzl) and [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl) without weakening foreign-code checks:**
  - Track `cc_deps` (`CcInfo` depset) separately from `rust_shims` in `ForeignInfo`, and set a `has_rust` boolean whenever any crate in the transitive graph specifies **`rust_deps != None`** (explicitly including `rust_deps = []` for Rust `std` imports!).
  - **Preserve foreign-code checks (`ForeignInfo.crates`):** populate `ForeignInfo.crates` whenever **`cc_deps != None or rust_deps != None`** (NOT from `shims`!), and key both `_check_axioms` (`rules.bzl:281`) and `_binary_impl` (`rules.bzl:240`) on `ForeignInfo.crates` so C-only crates without imports (e.g. C constructors) still require an `axioms` path and still refuse plain unhosted binaries.
  - **Analysis-time image selection (not load-time macro branching):** because `//compiler/cli/rattle` and `//compiler/cli/listing` set only `cc_deps = []` and reach `rust_deps` transitively through `//compiler/antt`, `link_image` and `image_library` must NOT pick `cc_binary` vs `rust_binary` from the binary's own macro arguments. Instead, declare both `tags = ["manual"]` C-only (`cc_binary`/`cc_library` over `imports.o` + `cc_deps` + `["-pthread", "-lc", "-lm"]`) and Rust-carrying image targets (or a small Starlark selector rule inspecting `ForeignInfo.has_rust` at analysis time) and forward the matching artifact! Skip `compile_shims` / `rattle shims` for individual crates whose own `rust_deps == None`.
- **2. Update docs and verify zero Rust symbols, preserved axiom checks, and transitive Rust binaries:**
  - Update [`rattle/compiler/backend/abi/ffi/README.md`](/rattle/compiler/backend/abi/ffi/README.md) (removing the note that C-only `cc_deps` images link Rust's toolchain and std).
  - Add a Bazel assertion checking that a C-only `//tests/ffi/...` image (e.g. `//tests/ffi/libc` or `//tests/ffi/values`) contains zero `rust_begin_unwind` / `core::panicking` symbols, AND add a negative test confirming a proved `rattle_binary` depending on a C-only `cc_deps` library without an `axioms` path still fails with `"adds foreign code to this program"`.
  - Verify `bazel test //tests/ffi/... //tests/programs/assuming/...`, build `//compiler/cli/rattle` and `//compiler/cli/listing` (confirming transitive `//compiler/antt` Rust shims still link cleanly), and pass `quest test --tier pr` on `x86_64-linux`.

## Related

- [Delete extern "Rust", rattle shims, rust_deps, and tests/ffi/rust](/quest/m4/zero-rust/delete-extern-rust-and-rust-ffi-tests.md) - removes the remaining `rust_deps` branch once `rattle/compiler/antt` drops `facade.rt`

## Hosts

- linux
- x86_64 - runs `bazel test //tests/ffi/... //tests/programs/assuming/...` and `quest test --tier pr`
