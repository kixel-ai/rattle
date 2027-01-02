# [M] Build native-Rattle antt-elab-shows: elaboration refusal pretty-printing and code explanations

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-elab-shows/` replacing `antt-elab`'s `elab/shows/` subsystem (`46.3k` non-test Rust LOC — largely repetitive per-error-code formatting arms that compress substantially via table-driven/helper formatting in Rattle) — rendering human- and agent-readable elaboration refusal explanations (type mismatches, boundary mismatches, missing/overlapping clauses, tactic refusals, and hole goals) from structured `antt-tree`/`antt-elab-matter` findings.

Non-goals: core declaration lowering (owned by [`/quest/m4/zero-rust/native-antt-elab-lowering.md`](/quest/m4/zero-rust/native-antt-elab-lowering.md)), or `antt report`/`info`/`tokens` JSON assembly (owned by [`/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md`](/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; extracted `elab/shows/` [46.3k LOC] into its own crate after PR `#247` round-2 review): ✅ isolate `elab/shows/` into its own diagnostic-rendering crate sitting cleanly *above* lowering/matter (applying the Wave-0 calibration rule to split type-mismatch/clause rendering from tactic-refusal rendering if projected native-Rattle size exceeds ~10k LOC; rejected: leaving 46k LOC of diagnostic pretty-printing inside `native-antt-elab-lowering.md`).

- **1. Table-driven elaboration refusal rendering (`shows.rt`, `mismatch.rt`, `clauses.rt`, `tactics.rt`):**
  - Port `elab/shows/` explanation builders for all error codes in [`antt/docs/elaborator/codes/`](/antt/docs/elaborator/codes/) (`TypeMismatch`, `BoundaryMismatch`, `ClauseNotConfirmed`, `MissingCases`, `OverlappingClauses`, `IndexEquationNotSolved`, `ImplicitNotDetermined`, `KernelRejected`, and tactic refusal codes) over `antt-elab-matter` + `antt-surface-fmt` printers.
- **2. Differential diagnostic conformance & verification:**
  - Differentially compare refusal codes, primary/secondary spans, and key rendered explanations against Rust `antt` across `antt/tools/statement-faults/` and negative elaboration fixtures.
  - Prove `//compiler/antt-elab-shows/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-surface-fmt: surface antt fmt and CST printer](/quest/m4/zero-rust/native-antt-surface-fmt.md) - provides surface term pretty-printing
- [Build native-Rattle antt-elab-matter: elaboration matter tables and value metadata](/quest/m4/zero-rust/native-antt-elab-matter.md) - provides structured `matter` tables for refusal explanations

## Related

- [Build native-Rattle antt-diagnostics and antt-ide: report wording, fillings, info, and tokens](/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md) - combines `elab-shows` with `session/words`, `report`, `fillings`, and `info`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-elab-shows/...` and runs differential refusal-wording tests
