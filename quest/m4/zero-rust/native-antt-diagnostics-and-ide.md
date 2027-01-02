# [M] Build native-Rattle antt-diagnostics and antt-ide: report wording, fillings, info, and tokens

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-diagnostics/` replacing `antt-elab`'s reporting/IDE/wording layers (`report.rs`, `message.rs`, `session/words/`, `session/reports.rs`, `ide.rs`, `ide/`, `fillings.rs`, `fillings/`, ~33k non-test Rust LOC — building directly atop `antt-elab-shows` and `antt-elab-matter`), [`antt-ide`](/antt/crates/antt-ide/Cargo.toml) (`1` `.rs` file, ~447 LOC), and the CLI query logic of [`antt-lsp`](/antt/crates/antt-lsp/Cargo.toml) (`info.rs`, ~933 LOC) — giving agents and `rattle` full structured error wording, `antt report` JSON profiling, verified blank-filling edits (`antt info FILE`), subexpression hover (`antt info FILE:L1:C1-L2:C2`), and `antt tokens` JSON output.

Non-goals: `elab/shows/` per-code elaboration pretty-printing (owned by [`/quest/m4/zero-rust/native-antt-elab-shows.md`](/quest/m4/zero-rust/native-antt-elab-shows.md)), the `antt lsp` JSON-RPC stdio server loop (owned in parallel by [`/quest/m4/zero-rust/native-antt-lsp.md`](/quest/m4/zero-rust/native-antt-lsp.md)), or CLI flag parsing (owned by [`/quest/m4/zero-rust/native-antt-cli-and-parity.md`](/quest/m4/zero-rust/native-antt-cli-and-parity.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; separated `elab/shows` and absorbed `session/words`+`reports` cleanly after PR `#247` round-2 review): ✅ place session wording, `report --json`, verified blank fillings, and `antt-ide` `Analysis` (`info`, `tokens`) in a clean native-Rattle crate *above* `antt-cache` and `antt-elab-shows` (applying the Wave-0 calibration rule to split `report`/`session/words` from `ide`/`fillings`/`info` if projected native-Rattle size exceeds ~10k LOC; rejected: introducing a cycle between reporting and elaboration).

- **1. Session wording & `antt report` JSON/text (`words.rt`, `message.rt`, `report.rt`):**
  - Combine `antt-elab-shows` refusal explanations with `session/words` project/session diagnostics.
  - Emit deterministic `antt report` text and JSON (per-declaration steps, memory, cached/rechecked status, axioms, holes, extensions, interface list, whole-executable build stamp, control-character sanitization on untrusted paths).
- **2. `Analysis`, verified blank fillings, `info`, and `tokens` (`ide.rt`, `fillings.rt`, `info.rt`):**
  - Port `antt-ide`'s `Span`/`TokenKind`/`Analysis` model, `fillings` (elaborated blank/implicit recovery verified against `antt-kernel`), `info` at a position or stretch (`FILE:L:C`, `FILE:L1:C1-L2:C2`, `FILE`), and `tokens` JSON output — matching the exact JSON schema in [`antt/docs/tooling.md`](/antt/docs/tooling.md).
- **3. Differential conformance & verification:**
  - Compare `report --json`, `info --json`, `tokens`, and refusal code/location output against Rust `antt` across `antt/lib`, `antt/port`, and `rattle/logic` fixtures.
  - Prove `//compiler/antt-diagnostics/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-elab-shows: elaboration refusal pretty-printing and code explanations](/quest/m4/zero-rust/native-antt-elab-shows.md) - renders elaboration refusal codes
- [Build native-Rattle antt-incremental-cache: .oantt early-cutoff reuse, interfaces, and cache oracles](/quest/m4/zero-rust/native-antt-incremental-cache.md) - supplies cached/rechecked session findings and analysis trees

## Related

- [Build native-Rattle antt-lsp: thin JSON-RPC stdio server over antt-diagnostics Analysis](/quest/m4/zero-rust/native-antt-lsp.md) - thin parallel `[S]` LSP server over this crate's `Analysis`
- [Build native-Rattle antt-cli binary and pass full AnTT parity and perf gate](/quest/m4/zero-rust/native-antt-cli-and-parity.md) - exposes `report`, `info`, and `tokens` in the standalone `antt` CLI

## Hosts

- linux
- x86_64 - proves `//compiler/antt-diagnostics/...` and runs differential JSON/diagnostic parity tests
