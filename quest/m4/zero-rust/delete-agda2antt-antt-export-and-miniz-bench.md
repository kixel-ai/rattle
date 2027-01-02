# [S] Delete dead Rust tools: agda2antt, antt-export, and zlib miniz_oxide benchmark

## Goal

Delete three unneeded upstream Rust components immediately — [`antt/tools/agda2antt/`](/antt/tools/agda2antt/Cargo.toml) (34 `.rs` files + `antt/third_party/agda/tools/agda2antt/src/agda.rs`, ~38.5k non-test LOC), [`antt/crates/antt-export/`](/antt/crates/antt-export/Cargo.toml) (18 `.rs` files, ~1.4k non-test LOC), and [`rattle/examples/zlib/benchmark/drivers/miniz_oxide.rs`](/rattle/examples/zlib/benchmark/drivers/miniz_oxide.rs) (1 `.rs` file) — while preserving the whole-library `antt print` read-back test coverage currently living in `antt-export/tests/reads_back.rs` and fixing `antt-elab`'s `include_str!` test reference to `agda2antt`.

Non-goals: deleting the already-checked-in [`antt/port/cubical/src/`](/antt/port/cubical/) `.antt` library, touching `antt-core --hashes`, or removing the C comparison drivers (`zlib.c`, `libdeflate.c`, `isa-l.c`) from `rattle/examples/zlib/benchmark/`.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; refined after PR `#247` round-1 review): ✅ delete `agda2antt`, `antt-export`, and `miniz_oxide.rs` outright while preserving `reads_back.rs` printer round-trip coverage and removing `lex.rs:836`'s `agda2antt` `include_str!` fixture (rejected: carrying 40k LOC of unused Rust tools; silently dropping `antt print` read-back tests).

- **1. Delete `antt/tools/agda2antt` and update `antt-elab` lex test:**
  - Remove the `include_str!` reference to `tools/agda2antt/src/names.rs` in [`antt/crates/antt-elab/src/tests/lex.rs:836`](/antt/crates/antt-elab/src/tests/lex.rs#L836) (deleting that `agda2antt`-specific test or replacing it with a small inline fixture so `cargo test -p antt-elab --lib` stays green).
  - Remove `antt/tools/agda2antt/`, `antt/third_party/agda/tools/agda2antt/`, and `antt/port/cubical/regen.sh`, and drop `"tools/agda2antt"` from [`antt/Cargo.toml`](/antt/Cargo.toml) workspace `members` (keeping `antt/Cargo.lock` consistent with `require_same_crates`).
  - Keep `antt/port/cubical/src/` and `antt/port/cubical/overrides/` intact.
- **2. Migrate `reads_back.rs` printer tests and delete `antt/crates/antt-export`:**
  - Migrate the two whole-library core-text printer read-back tests from [`antt/crates/antt-export/tests/reads_back.rs`](/antt/crates/antt-export/tests/reads_back.rs) (cited by `antt-cli` and `cli_print_surface.rs`) into `antt/crates/antt-text` or `antt/crates/antt/tests/` so `antt print` round-trip checking stays green as the parity oracle for the native rewrite.
  - Delete `antt/crates/antt-export/`, and clean out references from [`antt/devloop.sh`](/antt/devloop.sh), [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel) (if present), [`antt/docs/export-format.md`](/antt/docs/export-format.md), [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md), [`antt/docs/overview.md`](/antt/docs/overview.md), and `antt/tools/recursion-audit/`.
- **3. Delete all Rust codecs and Rust toolchain downloads from `rattle/examples/zlib/benchmark/`:**
  - Remove `miniz_oxide.rs` and clean out both `miniz_oxide` and `zlib-rs` / `libz-rs-sys` (plus `rustc`/`rust-std`/`llvm-tools` download entries) from [`rattle/examples/zlib/benchmark/build.sh`](/rattle/examples/zlib/benchmark/build.sh), `codecs.js`, `sources.txt`, and `README.md`, keeping only the native Rattle and C (`zlib`, `libdeflate`, `isa-l`) drivers.
- **4. Verification:**
  - Run `cd antt && ./devloop.sh --landing` (including `cargo test -p antt-elab --lib` and the migrated printer read-back tests) and `quest test --tier pr` (`antt-tests`, `antt-recursion-audit`, `bootstrap-static`, `reference-check`).

## Hosts

- linux
- x86_64 - runs `antt/devloop.sh --landing` and `quest test --tier pr`
