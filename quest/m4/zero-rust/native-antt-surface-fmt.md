# [M] Build native-Rattle antt-surface-fmt: surface antt fmt and CST printer

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-surface-fmt/` replacing `antt-elab`'s surface formatter and surface printer (`fmt.rs`, `fmt/`, `print.rs`, `print/`, ~12k non-test Rust LOC) — delivering `antt fmt [--check | --stdout] [--turn-imports]` and surface term/declaration pretty-printing over `antt-syntax`'s lossless CST with byte-identical output against Rust `antt fmt`, and relocating the `.antt` formatter golden fixtures (`antt/crates/antt-elab/tests/fmt/*.antt`) to `antt/tests/fixtures/fmt/`.

Non-goals: `.core.antt` parsing/printing, kernel `door`, or content digesting (owned in Wave 1 by [`/quest/m4/zero-rust/native-antt-core-text.md`](/quest/m4/zero-rust/native-antt-core-text.md)), or standalone `antt-core` rechecking.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; split from `native-antt-core-text.md` after PR `#247` round-2 review): ✅ split surface formatting/printing (~12k Rust LOC) out of `.core.antt` text handling (~38k Rust LOC) so `antt-surface-fmt` lands immediately in Wave 0 right after `antt-syntax` without waiting on `antt-kernel` (rejected: bundling ~50k Rust LOC into a single `[M]` quest).

- **1. Lossless CST formatter & surface printer (`fmt.rt`, `print.rt`):**
  - Implement `antt fmt [--check | --stdout] [--turn-imports]` over `antt-syntax`'s CST, preserving comments, doc comments, layout indentation, and width wrapping, plus surface term/declaration pretty-printing (including group-level bare tactic args per `m2/antt-printer-group-level-bare-tactic-args.md`).
- **2. Relocate golden fixtures & differential parity:**
  - Move `antt/crates/antt-elab/tests/fmt/*.antt` into `antt/tests/fixtures/fmt/` (updating Rust `antt-elab`'s formatter tests to read the shared fixtures so no regression tests are lost when `antt/crates/` is later purged).
  - Verify 100% byte-identical `antt fmt` output vs Rust `antt fmt` across `antt/tests/fixtures/fmt/`, `antt/lib`, `antt/port`, and `rattle/logic`.
- **3. Verification:**
  - Prove `//compiler/antt-surface-fmt/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`), record measured Rust-to-Rattle LOC ratio for Wave-0 sizing calibration, and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-syntax: lexer, layout, and CST parser](/quest/m4/zero-rust/native-antt-syntax.md) - provides lossless surface CST

## Related

- [Build native-Rattle antt-core-text: .core.antt parser/printer, kernel door, and digests](/quest/m4/zero-rust/native-antt-core-text.md) - handles `.core.antt` text and digests in Wave 1
- [Build native-Rattle antt-cli binary and pass full AnTT parity and perf gate](/quest/m4/zero-rust/native-antt-cli-and-parity.md) - wires `antt fmt` and `antt print`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-surface-fmt/...` and runs byte-for-byte `antt fmt` parity tests
