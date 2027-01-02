# [M] Build native-Rattle antt-elab-matter: elaboration matter tables and value metadata

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-elab-matter/` replacing `antt-elab`'s `matter` and value-summary metadata layer (`matter.rs`, `matter/`, `values.rs`, `values/`, ~36k non-test Rust LOC — shrinking via shared `antt-values` types) — extracting structured per-declaration `matter` tables (signatures, implicit/instance records, goal summaries, and term-to-span maps) consumed by `elab/shows` refusal rendering, `antt-diagnostics`, and `antt info`/`tokens`.

Non-goals: surface-to-tree declaration lowering (owned by [`/quest/m4/zero-rust/native-antt-elab-lowering.md`](/quest/m4/zero-rust/native-antt-elab-lowering.md)), `elab/shows/` refusal pretty-printing (owned by [`/quest/m4/zero-rust/native-antt-elab-shows.md`](/quest/m4/zero-rust/native-antt-elab-shows.md)), or tactic dispatch.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; split out of `native-antt-elab-lowering.md` after PR `#247` round-2 review): ✅ separate `matter/` + `values/` metadata extraction (~36k Rust LOC, deduplicated against `antt-values`) from both core lowering (~28k) and `elab/shows/` (~46k) so each crate is independently testable and provable (applying Wave-0 calibration to split `matter/` from `values/` if projected native-Rattle size exceeds ~10k LOC; rejected: lumping 110k Rust LOC into one `[M]` quest).

- **1. Structured `matter` & value-summary extraction (`matter.rt`, `values.rt`):**
  - Port the structured metadata records produced during declaration elaboration (declaration kinds, resolved parameter/implicit/instance bindings, span-to-term associations, and value-summary projections reusing `antt-values` directly).
- **2. Differential conformance & verification:**
  - Differentially compare extracted `matter` records against Rust `antt-elab` across representative `antt/lib` and `rattle/logic` modules.
  - Prove `//compiler/antt-elab-matter/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-elab-lowering: declaration lowering, records, and prelude relocation](/quest/m4/zero-rust/native-antt-elab-lowering.md) - produces lowered declaration groups and elaboration outputs

## Related

- [Build native-Rattle antt-elab-shows: elaboration refusal pretty-printing and code explanations](/quest/m4/zero-rust/native-antt-elab-shows.md) - renders refusal diagnostics using `matter` tables
- [Build native-Rattle antt-diagnostics and antt-ide: report wording, fillings, info, and tokens](/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md) - consumes `matter` for `report`, `info`, and `tokens`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-elab-matter/...` and runs differential metadata checks
