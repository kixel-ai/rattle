# [M] Build native-Rattle antt-core-text: .core.antt parser/printer, kernel door, and digests

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-text/` replacing [`antt-text`](/antt/crates/antt-text/Cargo.toml) (`66` `.rs` files, ~38.5k non-test Rust LOC — shrinking substantially by reusing `antt-syntax`'s Unicode invisible-character table and `antt-kernel`/`antt-terms`'s unified wire/term codecs instead of `antt-text`'s duplicated `binary.rs`/`invisible_table.rs`/`copy.rs`) — delivering `.core.antt` parsing and printing (`--standalone`, `--whole`), the kernel wire `door`, and content digesting (`iface_hash`, `body_hash`, `data_hash`, `record_hash`) with exact byte and hash parity against Rust `antt-text`.

Non-goals: surface `antt fmt` (owned in Wave 0 by [`/quest/m4/zero-rust/native-antt-surface-fmt.md`](/quest/m4/zero-rust/native-antt-surface-fmt.md)), or the standalone `antt-core` binary (owned by [`/quest/m4/zero-rust/native-antt-core-rechecker.md`](/quest/m4/zero-rust/native-antt-core-rechecker.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; split surface `fmt` into Wave 0 and deduplicated shared wire/unicode layers after PR `#247` round-2 review): ✅ keep `rattle/compiler/antt-text/` focused strictly on `.core.antt` text parsing/printing, kernel `door`, and content digests, reusing `antt-syntax`/`antt-terms`/`antt-kernel` directly (if Wave-0 calibration shows `.core.antt` parser + printer + `door` exceeds ~10k native-Rattle LOC, split `.core.antt` parser/printer from `door`/digest before claiming; rejected: bundling surface `fmt` + `.core.antt` + `antt-core` into one 50k-LOC `[M]` quest).

- **1. Core-text lexer/parser, printer, kernel door, and digest (`core_parse.rt`, `core_print.rt`, `door.rt`, `digest.rt`):**
  - Reuse `antt-syntax`'s invisible-character table and `antt-terms`/`antt-kernel`'s binary wire types (eliminating `antt-text`'s duplicated `binary.rs` and `invisible_table.rs`).
  - Implement `.core.antt` parsing, printing (`--standalone`, `--whole`), `door` item numbering/wire emission, and `digest` (`iface_hash`, `body_hash`, `data_hash`, `record_hash`) matching Rust `antt-text` byte-for-byte.
- **2. Differential conformance & verification:**
  - Run whole-library core-text print-and-read-back round-trip checks (matching the migrated `reads_back.rs` oracle) and content-hash parity checks against Rust `antt-text` across `antt/lib`, `antt/port`, and `rattle/logic`.
  - Prove `//compiler/antt-text/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-syntax: lexer, layout, and CST parser](/quest/m4/zero-rust/native-antt-syntax.md) - provides shared Unicode/invisible-character tables
- [Build native-Rattle antt-terms and antt-formats: unified session arena, whole-binary cache stamp, and .oantt layouts](/quest/m4/zero-rust/native-antt-terms-and-formats.md) - provides unified session terms, wire types, `.oantt` readers, and `Prim` definitions

## Related

- [Build native-Rattle antt-core: standalone zero-elaborator rechecker and built-in relocation](/quest/m4/zero-rust/native-antt-core-rechecker.md) - builds the standalone `antt-core` binary atop `antt-text`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-text/...` and runs differential core-text round-trip and digest parity tests
