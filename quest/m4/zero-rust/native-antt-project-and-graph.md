# [M] Build native-Rattle antt-project-and-graph: antt-project.json, mounts, symlink guards, and module DAG

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-project/` replacing the project-loading, filesystem-security, and module-dependency-graph half of `antt-elab`'s session layer (`project.rs`, `project/`, `directory.rs`, `session/{graph.rs,files.rs,tree.rs,texts.rs,groups.rs}`, ~18k non-test Rust LOC) — parsing `antt-project.json`, resolving mounted libraries with fail-closed symlink-escape and depth guards, discovering module trees, and computing topological module/declaration schedules.

Non-goals: multi-threaded execution and kernel admission scheduling (owned by [`/quest/m4/zero-rust/native-antt-session-and-scheduler.md`](/quest/m4/zero-rust/native-antt-session-and-scheduler.md)), or `.oantt` incremental caching (owned by [`/quest/m4/zero-rust/native-antt-incremental-cache.md`](/quest/m4/zero-rust/native-antt-incremental-cache.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; split project/graph loading [~18k LOC] from parallel execution [~32k LOC] after PR `#247` round-2 review): ✅ separate project config, symlink/mount security, and topological module graph construction from the parallel execution engine so each is an honestly sized `[M]` quest with isolated security and graph tests (rejected: bundling ~73k Rust LOC into `native-antt-session-and-scheduler.md`).

- **1. Project config & fail-closed filesystem loader (`project.rt`, `directory.rt`, `files.rt`):**
  - Parse `antt-project.json` via `antt-base::json` (mounts, `native-extensions`, allowed axioms, library roots) and enforce fail-closed symlink-escape, depth-limit, and path-traversal checks (preserving [`/quest/m2/antt-deserialization-and-security-hardening.md`](/quest/m2/antt-deserialization-and-security-hardening.md)).
- **2. Module tree & topological dependency graph (`tree.rt`, `graph.rt`, `groups.rt`):**
  - Build module trees (`mod` declarations, mounted libraries, duplicate-module refusal), extract import edges via `antt-syntax`/`antt-scope`, detect import cycles fail-closed, and produce deterministic topological schedules.
- **3. Differential conformance & verification:**
  - Differentially compare resolved project graphs, mounted paths, topological orders, and symlink-escape/cycle refusals against Rust `antt` across `antt/lib`, `antt/port`, `rattle/logic`, and negative project fixtures.
  - Prove `//compiler/antt-project/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-scope and modules: name resolution, blocks, applied modules, and exports](/quest/m4/zero-rust/native-antt-scope-and-modules.md) - parses module headers and imports to construct the module DAG

## Related

- [Build native-Rattle antt-session and parallel scheduler: pool execution, admission, and evacuation](/quest/m4/zero-rust/native-antt-session-and-scheduler.md) - executes the module DAG built here

## Hosts

- linux
- x86_64 - proves `//compiler/antt-project/...` and runs differential project-graph and symlink-guard tests
