# [M] Build native-Rattle antt-syntax: lexer, layout, and CST parser

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-syntax/` replacing `antt-elab`'s surface lexer, invisible-character tables, indentation/layout scanner, and concrete syntax tree (CST) parser (`antt/crates/antt-elab/src/{token.rs,token/,layout.rs,parse.rs,parse/,cst.rs}` + [`antt/third_party/unicode/invisible_table.rs`](/antt/third_party/unicode/invisible_table.rs), ~10k non-test LOC), verified with 100% differential parse parity against Rust `antt` across every `.antt` file in `antt/lib`, `antt/port`, `rattle/logic`, `rattle/compiler`, and `rattle/library`.

Non-goals: fixity/mixfix operator resolution or AST/tree lowering (owned by [`/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md`](/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md)), name scoping (owned by [`/quest/m4/zero-rust/native-antt-scope-and-modules.md`](/quest/m4/zero-rust/native-antt-scope-and-modules.md)), surface formatting/printing (owned by [`/quest/m4/zero-rust/native-antt-surface-fmt.md`](/quest/m4/zero-rust/native-antt-surface-fmt.md)), or elaboration.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit): ✅ split surface syntax cleanly out of monolithic `antt-elab` into its own small native-Rattle Bazel crate (`rattle/compiler/antt-syntax/`) in Wave 0 so it builds and proves in parallel with `antt-kernel` Phases 1–4 (rejected: porting `antt-elab` as one giant crate).

- **1. Lexer & Unicode invisible-character checks (`token.rt`, `unicode.rt`):**
  - Port `antt`'s surface token set, Unicode identifier/operator lexing, comments/doc comments, string/char/numeral literals, and invisible-character rejection table (regenerated cleanly as native `.rt` from `antt/tools/invisible-characters/invisible_characters.py` or ported directly from `invisible_table.rs`).
- **2. Layout & CST parser (`layout.rt`, `cst.rt`, `parse.rt`):**
  - Implement indentation-sensitive layout tokens (`where`, `do`, `mod`, `record`, `data`, `let`, clauses) and lossless CST construction with explicit recursion-depth / stack-budget checks returning `Result<Cst, ParseError>` (matching [`antt/docs/elaborator/appendix-grammar-and-names.md`](/antt/docs/elaborator/appendix-grammar-and-names.md) and [`antt/docs/surface-syntax.md`](/antt/docs/surface-syntax.md)).
  - Use explicit heap-allocated parse stacks or explicit depth counters so deeply nested adversarial inputs return a clean `LimitError`/`ParseError` without stack overflow.
- **3. Differential conformance harness:**
  - Add a differential test harness comparing native-Rattle `antt-syntax` tokens and CST structure/error-spotting against Rust `antt` across all `.antt` sources in `antt/lib`, `antt/port`, `rattle/logic`, `rattle/compiler`, `rattle/library`, and `antt/crates/antt-elab/src/tests/` parse fixtures (positive + negative).
- **4. Verification:**
  - Prove `//compiler/antt-syntax/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`), record measured Rust-to-Rattle LOC ratio and proving RAM/time for Wave-0 sizing calibration, pass 100% differential parse parity, and keep `quest test --tier pr` green.

## Required

- [Build native-Rattle antt-base: safe doubling-slab arena, bytes/SHA-256, BigNat, JSON, and memory meter](/quest/m4/zero-rust/native-antt-base-arena-and-meter.md) - provides `Span`, `LimitError`, and name/byte primitives

## Related

- [Build native-Rattle antt-ast-fixity and tree IR: AST, mixfix parsing, and antt-tree](/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md) - consumes `antt-syntax`'s CST
- [Build native-Rattle antt-surface-fmt: surface antt fmt and CST printer](/quest/m4/zero-rust/native-antt-surface-fmt.md) - consumes `antt-syntax`'s CST for `antt fmt`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-syntax/...` and runs corpus-wide differential parse tests
