# [M] Build native-Rattle antt-tactics-rewriting: tactic engine, rw, simp, grw, assumption, hlevel, and reify

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-tactics-rewriting/` replacing the rewriting/reflection half of [`antt-tactics`](/antt/crates/antt-tactics/Cargo.toml) (~35k non-test LOC): the shared tactic task runner & bounded step/data-witness discipline plus `assumption`, `rw`, `rw⁻¹`, `simp` (with `ruleset` indexing & `only`), `grw` (generalized rewriting by relations), `hlevel`, and `reify` (expression reification for verified AnTT solvers such as `antt/lib/solver`).

Non-goals: `cc`/`omega`/`search` (owned in parallel by [`/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md`](/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md)), `grind`/`grind_qf` (owned by [`/quest/m4/zero-rust/native-antt-tactics-grind.md`](/quest/m4/zero-rust/native-antt-tactics-grind.md)), whole-module corpus elaboration (owned by [`/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md`](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md)), or trusting tactic output (`rattle/compiler/antt-kernel` checks every emitted proof term).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; scoped conformance to goal-level fixtures after PR `#247` round-1 review): ✅ split `antt-tactics` (~84k non-test LOC) into three parallel `[M]` crates — rewriting/reflection (`antt-tactics-rewriting`), `cc`/`omega`/`search` (`antt-tactics-cc-omega-search`), and `grind`/`grind_qf` (`antt-tactics-grind`) — testing each on goal-level fixtures dumped from Rust `antt` so they do not depend circularly on `antt-elab` (rejected: requiring whole-module elaboration before `antt-elab` exists).

- **1. Tactic engine & fail-closed data-witness guard (`engine.rt`):**
  - Port the tactic task dispatch (`Around` queries, local step/node budgets, deterministic term/proof emission, fail-closed refusal when a tactic tries to synthesize a silent data witness per `m2/antt-fail-closed-tactics-and-patterns.md`).
- **2. Rewriting & reflection tactics (`assumption.rt`, `rw.rt`, `simp.rt`, `grw.rt`, `hlevel.rt`, `reify.rt`):**
  - Implement `assumption`, `rw`/`rw⁻¹` (path/equality rewriting, `at` targets, `RewriteNeedsPath`/`RewriteNoOccurrence`), `simp` (indexed `ruleset` lookup, `only [...]`, congruence lemmas, cycle guard), `grw` (preorder/equivalence relation rewriting), `hlevel` (automated `isProp`/`isSet`/h-level derivation), and `reify` (ring/linear-arithmetic term reflection into `antt/lib/solver`).
- **3. Goal-level differential conformance & verification:**
  - Differentially test every tactic on goal-level `Around` fixtures dumped from Rust `antt` (covering `antt/crates/antt-tactics/tests/` plus representative `rw`/`simp`/`grw`/`hlevel`/`reify` goals from `antt/lib/solver` and `rattle/logic`), verifying every emitted proof term passes `rattle/compiler/antt-kernel` and refusal codes match [`antt/docs/elaborator/codes/`](/antt/docs/elaborator/codes/). (Whole-module parity runs in [`/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md`](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md).)
  - Prove `//compiler/antt-tactics-rewriting/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-refiner-core: bidirectional typing, Miller unifier, and instance search](/quest/m4/zero-rust/native-antt-refiner-core.md) - provides the `Around` tactic interface, unifier, and value/conversion queries

## Related

- [Build native-Rattle antt-tactics-cc-omega-search: cc, omega, search, and arithmetic helpers](/quest/m4/zero-rust/native-antt-tactics-cc-omega-search.md) - parallel sibling tactic crate
- [Build native-Rattle antt-tactics-grind: grind and grind_qf combined deciders](/quest/m4/zero-rust/native-antt-tactics-grind.md) - parallel sibling tactic crate
- [Build native-Rattle antt-elab-tactics-and-plugins: tactic dispatch, plugin API, and module parity](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md) - runs whole-module tactic parity over `antt/lib` and `rattle/logic`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-tactics-rewriting/...` and runs goal-level differential tactic tests
