# [M] Build native-Rattle antt-scope and modules: name resolution, blocks, applied modules, and exports

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-scope/` replacing `antt-elab`'s scoping and module-block resolution subsystem (`scope.rs`, `scope/`, `live_scope.rs`, `carried.rs`, `carried/`, `exports.rs`, + `antt/third_party/agda/crates/antt-elab/src/scope/blocks.rs`, ~34k non-test Rust LOC), verified differentially against Rust `antt` across `antt/lib`, `antt/port`, and `rattle/logic`.

Non-goals: AST/fixity parsing or `antt-tree` IR definitions (owned by [`/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md`](/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md)), pattern-match compilation, or bidirectional type refinement.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; added Wave-0 calibration split rule after PR `#247` round-2 review): ✅ isolate name resolution, parameterized module blocks, applied modules, and privacy/export checking into its own focused `[M]` crate in Wave 0 — applying the Wave-0 calibration rule to split imports/exports/privacy from parameterized `mod X Γ where` blocks if projected native-Rattle size exceeds ~10k LOC (rejected: bundling scoping with AST/fixity/`antt-tree` into a 47k-LOC `[M]` quest).

- **1. Module imports, exports, and privacy (`scope.rt`, `exports.rt`, `carried.rt`):**
  - Implement `use`, `from ... use`, `pub`, `package`, re-exports, carried bindings, and fail-closed ambiguous-name / private-name exposure checks (preserving `m2/antt-elaborator-axiom-soundness.md` and `m2/close-antt-matcher-mount-and-elaborator-bugs.md`).
- **2. Named blocks, sections, and applied modules (`blocks.rt`, `live_scope.rt`):**
  - Implement parameterized named blocks (`mod X Γ where`), anonymous sections (`mod _`), applied modules (`use M t`, `use M ..`), local `where`/`let` scoping, and live-scope snapshots for downstream IDE/diagnostic queries (replacing `third_party/agda/.../blocks.rs`).
- **3. Differential conformance & verification:**
  - Differentially compare resolved names, export tables, and scope refusal codes ([`antt/docs/elaborator/codes/Scope-*.md`](/antt/docs/elaborator/codes/)) against Rust `antt` across `antt/lib`, `antt/port`, `rattle/logic`, and `antt/crates/antt-elab/src/tests/` scope fixtures.
  - Prove `//compiler/antt-scope/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-ast-fixity and tree IR: AST, mixfix parsing, and antt-tree](/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md) - provides surface AST, fixity tables, and `antt-tree` IR

## Related

- [Build native-Rattle antt-elab-lowering: declaration lowering, records, and prelude relocation](/quest/m4/zero-rust/native-antt-elab-lowering.md) - lowers scoped modules into `antt-tree` groups

## Hosts

- linux
- x86_64 - proves `//compiler/antt-scope/...` and runs differential scoping parity tests
