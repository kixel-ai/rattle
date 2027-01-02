# [S] Build native-Rattle antt-lsp: thin JSON-RPC stdio server over antt-diagnostics Analysis

## Goal

Implement a thin, zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-lsp/` replacing the LSP stdio server portion of [`antt-lsp`](/antt/crates/antt-lsp/Cargo.toml) (`server.rs` 953 LOC, `framing.rs` 85 LOC, `position.rs` 162 LOC, plus `antt/third_party/lsp-server/crates/antt-lsp/src/framing.rs`, ~1.2k non-test LOC total) over `antt-diagnostics`'s `Analysis` and `antt-base::json`, and wire `antt lsp [--stdio]` into `//compiler/antt-cli:antt` — preserving the documented LSP subcommand advertised in [`skills/antt/SKILL.md:32`](/skills/antt/SKILL.md#L32), [`antt/README.md`](/antt/README.md), and [`/quest/m2/expose-print-texts-and-antt-project.md`](/quest/m2/expose-print-texts-and-antt-project.md) without blocking `rattle` compiler cutover (gated on the final Rust purge instead).

Non-goals: reimplementing hover/token/fillings analysis (reused directly from `rattle/compiler/antt-diagnostics`), or adding new LSP extensions beyond [`antt/docs/tooling.md`](/antt/docs/tooling.md).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; unblocked `native-antt-cli` / `rattle` cutover from `antt-lsp` and wired `antt-lsp` as a requirement of the final purge after PR `#247` round-2 review): ✅ keep `antt lsp` by porting its ~1.2k-LOC JSON-RPC stdio transport/position adapter as a parallel `[S]` leaf crate atop `antt-diagnostics` and `antt-base::json` that never blocks `rattle` compiler cutover, while requiring it before Rust `antt` is purged (rejected: dropping an advertised public CLI command; letting LSP hold up `rattle` compiler cutover).

- **1. Content-Length framing, UTF-16 positions, and LSP loop (`framing.rt`, `position.rt`, `server.rt`):**
  - Implement bounded `Content-Length` stdio JSON-RPC framing (replacing `third_party/lsp-server/.../framing.rs`), UTF-8 ↔ UTF-16 line/column conversion (`position.rt`), and the `initialize` / `didOpen` / `didChange` / `didSave` (reloading diagnostics) / `didClose` / `hover` / `definition` / `semanticTokens` / `textDocument/formatting` (via `antt-surface-fmt`) / `diagnostics` / `shutdown` dispatch loop over `antt-diagnostics::Analysis`.
  - Wire `antt lsp [--stdio]` into `rattle/compiler/antt-cli/` (if `native-antt-cli-and-parity.md` has already landed, hook it up directly here; otherwise expose the `run_lsp` entry point for `antt-cli`).
- **2. Differential conformance & verification:**
  - Port the stdio session tests from `antt/crates/antt-lsp/src/tests.rs` (including `antt/bench/workload/measure_lsp.py` smoke) and verify identical JSON-RPC responses against Rust `antt lsp`.
  - Prove `//compiler/antt-lsp/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-surface-fmt: surface antt fmt and CST printer](/quest/m4/zero-rust/native-antt-surface-fmt.md) - provides whole-document formatting for `textDocument/formatting`
- [Build native-Rattle antt-diagnostics and antt-ide: report wording, fillings, info, and tokens](/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md) - provides `Analysis`, `info`, `tokens`, and diagnostics

## Related

- [Build native-Rattle antt-cli binary and pass full AnTT parity and perf gate](/quest/m4/zero-rust/native-antt-cli-and-parity.md) - sibling CLI binary that does not block on LSP for `rattle` cutover
- [Purge remaining Rust antt workspace, rules_rust, rust-overlay, and add zero-Rust gate](/quest/m4/zero-rust/purge-rust-antt-workspace-and-toolchains.md) - requires `native-antt-lsp` before deleting Rust `antt-lsp`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-lsp/...` and runs JSON-RPC stdio conformance tests
