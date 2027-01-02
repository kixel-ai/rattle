# [S] Delete extern "Rust", rattle shims, rust_deps, and tests/ffi/rust

## Goal

Permanently delete Rattle's `extern "Rust"` FFI machinery — `#[rust_path]`, `#[rust_name]`, `Implementation::Rust`, `rattle shims`, [`rattle/compiler/backend/abi/ffi/foreign/src/{rust.rt,shims.rt}`](/rattle/compiler/backend/abi/ffi/foreign/src/) and their specs/proofs, `rust_deps` / `compile_shims` / `@rules_rust` branches in [`rattle/bazel/foreign.bzl`](/rattle/bazel/foreign.bzl) and [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl), and all `extern "Rust"`-only tests — while porting every general foreign-FFI / verdict / axiom test that currently uses `extern "Rust"` onto `extern "C"` so zero foreign-verdict or C-hosted library test coverage is lost.

Non-goals: touching `extern "C"` or `extern "Rattle"` FFI (both stay intact and fully tested via `//tests/ffi/...`), or deleting the `antt/` Cargo workspace / `@rules_rust` from `MODULE.bazel` (owned by [`/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md`](/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; verified downstream callers across `moq`/`kodecs`/`klaw`/`snek` and enumerated all in-tree `extern "Rust"` tests after PR `#247` round-1 review): ✅ delete `extern "Rust"` completely once `rattle/compiler/antt` drops `facade.rt` and `kixel-ai/snek` migrates its 5 `extern "Rust"` files (`rattle/hosted/src/{main,shims}.rt`, `rattle/hosted/example/src/main.rt`, `rattle/native_crypto/src/foreign.rt`, `rattle/native_bench/src/lib.rt`; repo-wide grep confirmed `moq`, `kodecs`, and `klaw` have zero `extern "Rust"` callers), porting all general foreign-verdict/axiom tests onto `extern "C"` so zero coverage is lost (rejected: keeping dead `extern "Rust"` compiler and shim machinery; silently deleting general FFI verdict tests).

- **1. Delete `extern "Rust"` from the compiler frontend, prover, ABI/FFI backend, and CLI:**
  - Remove `extern "Rust"` parsing/resolution (`#[rust_path]`, `#[rust_name]`, `rust_path` in `compiler/types/src/definition.rt` and `compiler/types/src/item/signature.rt`, emitting a clear error if `extern "Rust"` is written).
  - Delete `rattle shims` subcommand from `compiler/cli/`, `compiler/driver/src/outputs.rt`, and `compiler/backend/abi/ffi/foreign/src/{rust.rt,shims.rt}` (along with `proofs/{Answers,Invariants}/Shims.antt` and `compiler/proving/` `extern "Rust"` rules).
- **2. Remove `rust_deps` from `rattle/bazel/` and migrate vs delete every `extern "Rust"` test:**
  - Delete `rust_deps`, `compile_shims`, and all `@rules_rust` loads/rules from [`rattle/bazel/foreign.bzl`](/rattle/bazel/foreign.bzl) and [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl) (all C FFI targets already use pure `@rules_cc` from [`/quest/m4/zero-rust/decouple-c-ffi-from-rules-rust.md`](/quest/m4/zero-rust/decouple-c-ffi-from-rules-rust.md)).
  - **Port to `extern "C"` (preserving foreign verdict, axiom selection, prover claim, and C-hosted library coverage):**
    - `rattle/tests/ffi/library/src/lib.rt` (replace `u64::isqrt` Rust import with a tiny C helper in `cc_deps`)
    - `rattle/tests/ffi/verdict/src/main.rt` (keep C `helpers.c` verdict test; drop only the Rust `std` import)
    - `rattle/tests/programs/assuming/src/main.rt` (port axiom-selection test to `extern "C"`)
    - `rattle/tests/prover/claims.sh` and `rattle/tests/prover/collisions.sh` (port `extern "Rust"` fixtures to `extern "C"`)
    - `rattle/compiler/proving/proof-terms/tests/examples/derived/foreign/src/lib.rt` (port to `extern "C"`)
    - C-applicable cases in `rattle/tests/errors/foreign/{blocks,drop_marks,drops,markers,models,signatures,uses}.rt`
  - **Delete (`extern "Rust"`-only tests):** `rattle/tests/ffi/rust/` (`helpers.rs`, `handles/code.rs`, `host/main.rs`) and Rust-only error fixtures (`#[rust_path]`/`#[rust_name]`/opaque Rust handle tests) in `rattle/tests/errors/foreign/`.
  - Update [`rattle/compiler/backend/abi/ffi/README.md`](/rattle/compiler/backend/abi/ffi/README.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md), [`rattle/logic/foreign/README.md`](/rattle/logic/foreign/README.md), and [`skills/rattle/references/advanced.md`](/skills/rattle/references/advanced.md) (with maintainer sign-off for `skills/` edits per `quest context`).
- **3. Verification & bootstrap:**
  - Confirm `rg -n 'extern "Rust"|rust_path|rust_name|rust_deps|rattle_shim' rattle/ skills/` returns zero hits outside historical notes.
  - Run a seeded 5-stage `stage4 == stage5` bootstrap (documenting any migration note in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md)), `bazel test //tests/ffi/... //tests/programs/assuming/... //tests/errors/foreign/... //tests/prover/...`, and `quest test --tier gate`.

## Waiting

- kixel-ai/snek: [`kixel-ai/snek#943`](https://github.com/kixel-ai/snek/issues/943) retires `antt.shims` and migrates `rattle/hosted/example`, `rattle/native_crypto/src/foreign.rt`, and `rattle/native_bench/src/lib.rt` off `extern "Rust"` (check with `gh issue view -R kixel-ai/snek 943 --json state`)

## Required

- [Decouple C-only cc_deps in rattle/bazel/foreign.bzl from rules_rust](/quest/m4/zero-rust/decouple-c-ffi-from-rules-rust.md) - ensures C-only FFI already links via pure `@rules_cc`
- [Cut over rattle/compiler/antt and bootstrap to native-Rattle AnTT, deleting antt-facade and bootstrap/image](/quest/m4/zero-rust/wire-native-antt-into-rattle-and-drop-image.md) - removes the sole in-repo consumer of `extern "Rust"` (`facade.rt`)

## Related

- [Purge remaining Rust antt workspace, rules_rust, rust-overlay, and add zero-Rust gate](/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md) - removes `@rules_rust` from `MODULE.bazel` right after this lands

## Hosts

- linux
- x86_64 - runs seeded 5-stage bootstrap, `bazel test //tests/ffi/...`, and `quest test --tier gate`
