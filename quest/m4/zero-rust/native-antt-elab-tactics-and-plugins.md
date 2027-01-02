# [M] Build native-Rattle antt-elab-tactics-and-plugins: tactic dispatch, plugin API, and module parity

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-elab-tactics/` replacing the tactic-form dispatch, native plugin API, and per-module elaboration driver of [`antt-elab`](/antt/crates/antt-elab/Cargo.toml) (`elab/forms`, `tactic.rs`, `plugin.rs`, `passes.rs`, `habits.rs`, ~10k non-test Rust LOC) — wiring all 12 native tactics (`rw`, `rw⁻¹`, `simp`, `grw`, `assumption`, `hlevel`, `reify`, `cc`, `omega`, `search`, `grind`, `grind_qf`, plus `first_of`/`cap`) and a direct native-Rattle plugin interface (replacing `antt-facade`'s `Project`/`Packer`/replay FFI bridge), and running whole-module differential elaboration parity across tactic-heavy modules of `antt/lib`, `antt/port`, and `rattle/logic`.

Non-goals: multi-module project graph loading (owned by [`/quest/m4/zero-rust/native-antt-project-and-graph.md`](/quest/m4/zero-rust/native-antt-project-and-graph.md)), parallel session scheduling (owned by [`/quest/m4/zero-rust/native-antt-session-and-scheduler.md`](/quest/m4/zero-rust/native-antt-session-and-scheduler.md)), or `.oantt` incremental caching.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit): ✅ place tactic-form registration, native plugin hooks, and whole-module corpus tactic parity in a dedicated `[M]` crate after all three tactic crates and `antt-elab-lowering` exist (rejected: testing whole-module tactic parity inside the individual tactic crates before module lowering exists).

- **1. Tactic form dispatch, surface builder API, & native plugin trait (`forms.rt`, `tactic.rt`, `build.rt`, `plugin.rt`, `passes.rt`):**
  - Register every built-in tactic form from `antt-tactics-rewriting`, `antt-tactics-cc-omega-search`, and `antt-tactics-grind` (plus `first_of`/`cap` in `antt-refiner-core`) with exact option/argument checking (`only`, `at`, `ruleset`, step caps).
  - Port the surface declaration-group builder API from [`antt/crates/antt-elab/src/build.rs`](/antt/crates/antt-elab/src/build.rs) (~4.2k LOC: `Group`, `NameTable`, `Var`, currently driven by `rattle/compiler/antt-facade/src/replay.rs`) plus a clean native-Rattle plugin trait supporting Rattle's embedded proof modules and synthetic term/snippet injection directly in-process (zero FFI handle tables or `Packer` command streams).
- **2. Whole-module tactic corpus conformance:**
  - Differentially elaborate tactic-heavy single modules across `antt/lib` (including `lib/solver`), `antt/port`, and `rattle/logic` vs Rust `antt check`, asserting 100% admission agreement in `rattle/compiler/antt-kernel`, identical statement hashes, and matching refusal codes.
- **3. Verification:**
  - Prove `//compiler/antt-elab-tactics/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-elab-lowering: declaration lowering, records, and prelude relocation](/quest/m4/zero-rust/native-antt-elab-lowering.md) - provides surface-to-tree declaration lowering
- [Build native-Rattle antt-tactics-rewriting: tactic engine, rw, simp, grw, assumption, hlevel, and reify](/quest/m4/zero-rust/native-antt-tactics-rewriting.md) - provides rewriting and reflection tactics
- [Build native-Rattle antt-tactics-grind: grind and grind_qf combined deciders](/quest/m4/zero-rust/native-antt-tactics-grind.md) - provides `grind`/`grind_qf` (transitively bringing `cc`/`omega`/`search`)

## Related

- [Build native-Rattle antt-project-and-graph: antt-project.json, mounts, symlink guards, and module DAG](/quest/m4/zero-rust/native-antt-project-and-graph.md) - loads multi-module projects above single-module elaboration

## Hosts

- linux
- x86_64 - proves `//compiler/antt-elab-tactics/...` and runs whole-module tactic parity tests
