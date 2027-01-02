# [M] Build native-Rattle antt-matches: dependent pattern-match compiler

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-matches/` replacing [`antt-matches`](/antt/crates/antt-matches/Cargo.toml) (`60` `.rs` files, ~38.3k non-test LOC), covering dependent, deep, overlapping, record (`..`), list-literal, `pattern abbrev`, structural-recursion, coverage, and unreachable-clause match compilation per [`antt/docs/elaborator/matches/README.md`](/antt/docs/elaborator/matches/README.md), verified differentially against Rust `antt-matches` on its match-fault/match-law fixtures (relocating `antt/crates/antt-matches/tests/fx/` to `antt/tests/fixtures/matches/` so regression cases survive the final purge).

Non-goals: value-side index unification during elaboration (owned by [`/quest/m4/zero-rust/native-antt-refiner-decls.md`](/quest/m4/zero-rust/native-antt-refiner-decls.md)), or proving semantic completeness of the match compiler (it sits outside the soundness TCB; `antt-kernel` re-checks every emitted eliminator term).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; added Wave-0 sizing calibration & fixture relocation after PR `#247` round-2 review): ✅ port `antt-matches` as its own standalone native-Rattle crate in Wave 0 so it develops and proves independently of `antt-values` and `antt-refiner` — applying the Wave-0 calibration rule to split splitting-tree/coverage from structural-recursion/clause-matrix if projected native-Rattle size exceeds ~10k LOC (rejected: merging pattern-match compilation into `antt-refiner`; leaving `.antt` test fixtures inside `antt/crates/`).

- **1. Core decision-tree & coverage engine (`rattle/compiler/antt-matches/src/`):**
  - Port the splitting tree, case/clause matrix, forced-pattern / index-equation hooks, exact-split vs overlapping-clause detection, missing-case / unreachable-clause reporting, structural termination check (with explicit recursion-depth / fuel bounds returning `Result<_, LimitError>`), and `elim`-tree emission.
  - Preserve all `m2` match soundness fixes (`antt-fail-closed-tactics-and-patterns.md`, `close-antt-matcher-mount-and-elaborator-bugs.md`, `E289`/`R74`/`R129`).
- **2. Relocate match fixtures & differential conformance against Rust `antt-matches`:**
  - Relocate `antt/crates/antt-matches/tests/fx/` into `antt/tests/fixtures/matches/` (updating Rust `antt-matches`'s test path so both Rust and native suites share one fixture corpus).
  - Run the match-law (`antt/tools/match-laws`), match-fault `.antt` test texts (`antt/tools/match-faults/texts/` — noting `faults.py` patches Rust sources and is retired at purge), and relocated `antt/tests/fixtures/matches/` corpora differentially against Rust `antt-matches`, asserting identical acceptance/refusal codes (`MissingCases`, `OverlappingClauses`, `UnreachableClause`, `NotStructural`, `NotExactSplit`) and eliminator structure.
- **3. Verification:**
  - Prove `//compiler/antt-matches/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-ast-fixity and tree IR: AST, mixfix parsing, and antt-tree](/quest/m4/zero-rust/native-antt-ast-fixity-and-tree-ir.md) - provides the flat tree IR and pattern/clause nodes consumed by `antt-matches`

## Related

- [Build native-Rattle antt-refiner-decls: declaration groups, derived eliminators, and match lowering](/quest/m4/zero-rust/native-antt-refiner-decls.md) - integrates `antt-matches` with value-side unification

## Hosts

- linux
- x86_64 - proves `//compiler/antt-matches/...` and runs differential match-law/fault suites
