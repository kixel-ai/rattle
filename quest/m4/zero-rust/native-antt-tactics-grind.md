# [M] Build native-Rattle antt-tactics-grind: grind and grind_qf combined deciders

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-tactics-grind/` replacing `grind` and `grind_qf` in [`antt-tactics`](/antt/crates/antt-tactics/Cargo.toml) (`src/grind/`, ~29.6k non-test Rust LOC) — combining congruence closure, case splitting, equality propagation, and linear arithmetic atop `rattle/compiler/antt-tactics-cc-omega-search/` with strict `Result<_, LimitError>` bounds and kernel-verified proof reconstruction, verified on goal-level differential fixtures dumped from Rust `antt` (relocating `antt/crates/antt/tests/trees/grind/` to `antt/tests/fixtures/grind/`).

Non-goals: `cc`/`omega`/`search` or arithmetic helpers (owned by [`/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md`](/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md)), or whole-module elaboration (owned by [`/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md`](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; corrected measured LOC to 29.6k and added Wave-0 calibration split rule after PR `#247` round-2 review): ✅ give `grind` and `grind_qf` their own focused `[M]` crate — applying the Wave-0 calibration rule to split `grind_qf` core E-graph/case-split loop from quantified E-matching/instantiation if projected native-Rattle size exceeds ~10k LOC (rejected: combining `cc`/`omega`/`search`/`grind` into one ~50k-LOC `[M]` quest).

- **1. Combined SMT-style deciders (`grind.rt`, `grind_qf.rt`, `cases.rt`):**
  - Build `grind` and `grind_qf` directly on `antt-tactics-cc-omega-search`'s congruence closure, linear arithmetic, and rule helpers, integrating bounded case splitting, E-matching / instantiation, and deterministic proof-term reconstruction under explicit `Result<_, LimitError>` caps.
- **2. Goal-level differential conformance & verification:**
  - Relocate `antt/crates/antt/tests/trees/grind/` fixtures to `antt/tests/fixtures/grind/` (updating Rust `antt`'s test path).
  - Differentially test `grind` and `grind_qf` against Rust `antt-tactics` on goal-level `Around` fixtures dumped from Rust `antt` (covering `antt/crates/antt-tactics/tests/`, `antt/tests/fixtures/grind/`, and representative Rattle-generated `grind` obligations), asserting every emitted proof term passes `rattle/compiler/antt-kernel` and refusal codes match [`antt/docs/elaborator/codes/tactic-grind.md`](/antt/docs/elaborator/codes/tactic-grind.md).
  - Prove `//compiler/antt-tactics-grind/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-tactics-cc-omega-search: cc, omega, search, and arithmetic helpers](/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md) - provides congruence closure, `omega`, and shared arithmetic/rule helpers

## Related

- [Build native-Rattle antt-elab-tactics-and-plugins: tactic dispatch, plugin API, and module parity](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md) - registers `grind`/`grind_qf` and runs whole-module corpus parity

## Hosts

- linux
- x86_64 - proves `//compiler/antt-tactics-grind/...` and runs goal-level differential `grind`/`grind_qf` tests
