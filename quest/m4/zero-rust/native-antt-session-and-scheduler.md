# [M] Build native-Rattle antt-session and parallel scheduler: pool execution, admission, and evacuation

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-session/` replacing the parallel-execution, admission, and remaining session orchestration modules of `antt-elab`'s session layer (`session.rs`, every `session/*.rs` file not owned by `antt-project`, `antt-cache`, or `antt-diagnostics` — including `entry`, `checking`, `checks`, `admit`, `refining`, `standing`, `walks`, `checked`, `prelude`, `options`, `recorded`, `record_use`, `kernel`, `hooks`, `task`, `below`, `ahead`, `rests`, `operators`, `host`, `fetched`, `functions`, `declarations`, `instances`, `tactics`, `held`, `native_walk`, `to_come`, `imported` — plus `by_need.rs`, `evacuate.rs`, `long.rs`, `judged.rs`, `second_reading.rs`, ~44k non-test Rust LOC total) — scheduling multi-module elaboration + `rattle/compiler/antt-kernel` admission across threads via Rattle's existing [`rattle/compiler/pool`](/rattle/compiler/pool/) with deterministic `-j 1` vs `-j N` parity (`--no-cache` mode).

Non-goals: `antt-project.json` loading and module DAG discovery (owned by [`/quest/m4/zero-rust/native-antt-project-and-graph.md`](/quest/m4/zero-rust/native-antt-project-and-graph.md)), `.oantt`/`.antt-interface` incremental caching (owned by [`/quest/m4/zero-rust/native-antt-incremental-cache.md`](/quest/m4/zero-rust/native-antt-incremental-cache.md)), or `session/words` diagnostic wording (owned by [`/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md`](/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; separated `antt-project` [18k] and `session/words` [10k] out of `antt-session` after PR `#247` round-2 review): ✅ focus `antt-session` strictly on parallel task execution, `by_need` loading, evacuation, and `antt-kernel` admission over `rattle/compiler/pool` (applying the Wave-0 calibration rule to split `by_need`/evacuation from the core parallel scheduler if projected native-Rattle size exceeds ~10k LOC; rejected: bundling ~73k Rust LOC into one `[M]` quest).

- **1. Parallel session & kernel admission (`session.rt`, `checking.rt`, `admit.rt`):**
  - Execute module and proof tasks from `antt-project`'s DAG concurrently via [`rattle/compiler/pool`](/rattle/compiler/pool/) (`-j N`, configurable worker stack size via `std::thread::Builder::stack_size`), handing every finished declaration to `rattle/compiler/antt-kernel` for sound admission.
- **2. On-demand loading, evacuation, and second-reading (`by_need.rt`, `evacuate.rt`, `long.rt`, `second_reading.rt`):**
  - Implement on-demand item loading (`by_need`), sealed-body evacuation (`evacuate`), large-body offloading (`long`), and second-reading audit support (`second_reading`).
- **3. Parallel determinism oracle & verification:**
  - Run `-j 1` vs `-j 8` `--no-cache` differential checks (porting `schedule_oracle`, `parallel_oracle`, and `library_session_oracle`) over `antt/lib`, `antt/port`, and `rattle/logic` against Rust `antt check --no-cache`.
  - Prove `//compiler/antt-session/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-project-and-graph: antt-project.json, mounts, symlink guards, and module DAG](/quest/m4/zero-rust/native-antt-project-and-graph.md) - supplies validated project configuration and topological module DAG
- [Build native-Rattle antt-elab-tactics-and-plugins: tactic dispatch, plugin API, and module parity](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md) - elaborates individual modules with full tactic and plugin support

## Related

- [Build native-Rattle antt-incremental-cache: .oantt early-cutoff reuse, interfaces, and cache oracles](/quest/m4/zero-rust/native-antt-incremental-cache.md) - layers fail-closed `.oantt` and `.antt-interface` caching onto `antt-session`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-session/...` and runs `-j 1` vs `-j N` parallel oracles
