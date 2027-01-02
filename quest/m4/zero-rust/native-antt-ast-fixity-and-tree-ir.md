# [M] Build native-Rattle antt-ast-fixity and tree IR: AST, mixfix parsing, and antt-tree

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-tree/` replacing [`antt-tree`](/antt/crates/antt-tree/Cargo.toml) (`14` `.rs` files, ~6.0k non-test LOC) and `antt-elab`'s AST & mixfix/fixity layer (`ast.rs`, `fixity.rs`, `fixity/`, `names.rs`, `nearest.rs`, + `antt/third_party/rust/crates/antt-elab/src/nearest.rs`, ~6.5k non-test LOC) — ~12.5k non-test Rust LOC total — providing the surface AST, fail-closed `infix`/`infixl`/`infixr` mixfix parser, typo suggestions, flat declaration-group tree IR, and `Looks`/`Around` traits.

Non-goals: module/import/block scoping and privacy enforcement (owned by [`/quest/m4/zero-rust/native-antt-scope-and-modules.md`](/quest/m4/zero-rust/native-antt-scope-and-modules.md)), pattern-match compilation (owned by [`/quest/m4/zero-rust/native-antt-matches.md`](/quest/m4/zero-rust/native-antt-matches.md)), or type refinement.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; split from `native-antt-scope-and-tree-ir.md` after PR `#247` round-1 review): ✅ separate AST/fixity/`antt-tree` (~12.5k Rust LOC) from module/block name resolution (~34k Rust LOC) so both stay genuinely `[M]` and unblock `antt-matches` and `antt-scope` cleanly in Wave 0 (rejected: combining ~47k Rust LOC into one `[M]` quest).

- **1. Surface AST & fail-closed mixfix/fixity parser (`ast.rt`, `fixity.rt`, `nearest.rt`):**
  - Lower `antt-syntax`'s CST into the surface AST, resolve `infix`/`infixl`/`infixr` precedence and mixfix operators, and reject ambiguous operator/fixity combinations fail-closed (preserving `m2` soundness fixes from `antt-elaborator-axiom-soundness.md` and `close-antt-matcher-mount-and-elaborator-bugs.md`).
  - Port typo-suggestion edit distance (`nearest.rt`, replacing `third_party/rust/.../nearest.rs`).
- **2. Flat declaration-group tree IR & `Looks`/`Around` interfaces (`tree.rt`, replacing `antt-tree`):**
  - Define the flat declaration-group tree IR handed to `antt-refiner` and `antt-matches`, plus the cache-recording `Looks` trait and tactic-callback `Around` trait ([`antt/docs/elaborator/crates.md`](/antt/docs/elaborator/crates.md)) and shared diagnostic data types (`Note`, `DeclKind`, `Signature`) so reporting sits cleanly *above* elaboration with zero dependency cycle.
- **3. Differential conformance & verification:**
  - Differentially test AST lowering, mixfix precedence/ambiguity errors, and `antt-tree` serialization against Rust `antt` across `antt/lib`, `antt/port`, `rattle/logic`, and `antt/crates/antt-elab/src/tests/` fixity fixtures.
  - Prove `//compiler/antt-tree/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-syntax: lexer, layout, and CST parser](/quest/m4/zero-rust/native-antt-syntax.md) - produces the CST consumed by AST/fixity lowering

## Related

- [Build native-Rattle antt-scope and modules: name resolution, blocks, applied modules, and exports](/quest/m4/zero-rust/native-antt-scope-and-modules.md) - resolves names over `antt-tree`'s AST
- [Build native-Rattle antt-matches: dependent pattern-match compiler](/quest/m4/zero-rust/native-antt-matches.md) - operates on `antt-tree`'s pattern/clause IR

## Hosts

- linux
- x86_64 - proves `//compiler/antt-tree/...` and runs differential AST/fixity parity tests
