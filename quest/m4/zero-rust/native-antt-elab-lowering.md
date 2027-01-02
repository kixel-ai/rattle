# [M] Build native-Rattle antt-elab-lowering: declaration lowering, records, and prelude relocation

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-elab-lowering/` replacing the core surface-to-tree declaration lowering layer of [`antt-elab`](/antt/crates/antt-elab/Cargo.toml) (`elab/{mod.rs,seen.rs,shown_calls.rs,around.rs,error.rs,termmap.rs,parts.rs,read_again.rs,meta.rs,hand.rs,shared_parts.rs,derived.rs,surface.rs}`, `trees/`, `records.rs`, ~28k non-test Rust LOC) — lowering scoped surface declarations into `antt-tree` declaration groups and wiring non-tactic groups through `antt-refiner-decls` into `rattle/compiler/antt-kernel` — and relocate `antt/crates/antt-elab/prelude/{Prim,Axiom,Derive}.antt` to `antt/builtin/prelude/` (updating `build.rs` and `antt.BUILD.bazel` so all freshness stamps and gates cover the moved preludes).

Non-goals: `matter/` metadata/value tables (owned in parallel by [`/quest/m4/zero-rust/native-antt-elab-matter.md`](/quest/m4/zero-rust/native-antt-elab-matter.md)), `elab/shows/` refusal pretty-printing (owned by [`/quest/m4/zero-rust/native-antt-elab-shows.md`](/quest/m4/zero-rust/native-antt-elab-shows.md)), or tactic-form dispatch & plugins (owned by [`/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md`](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; separated `elab/shows/` [46k] and `matter/` [27k] from core lowering [28k] and wired `build.rs`/`antt.BUILD.bazel` stamp checks after PR `#247` round-2 review): ✅ keep `antt-elab-lowering` strictly to core surface-to-tree declaration lowering (~28k Rust LOC) and relocate `prelude/{Prim,Axiom,Derive}.antt` into `antt/builtin/prelude/` (already covered by `antt/builtin/**` in `steps.sh`, `rattle-proofs.sh`, `quest.toml`, `nightly.yml`, and `antt_src.bzl` from `antt-base`) while updating `antt/crates/antt-elab/build.rs` and `rattle/bazel/antt.BUILD.bazel` in the same PR (rejected: bundling ~110k Rust LOC into one `[M]` quest; moving `prelude/` without updating `build.rs` and Bazel globs).

- **1. Relocate shared prelude sources (`antt/builtin/prelude/`) and verify stamp sensitivity:**
  - Move `antt/crates/antt-elab/prelude/{Prim,Axiom,Derive}.antt` to `antt/builtin/prelude/`, and embed them in native `antt-elab-lowering` via the shared `antt-base` Bazel/`bootstrap.sh` embedding mechanism (respecting Rattle's `include_str!` crate-root containment rule in `paths.rt`).
  - Update Rust `antt-elab`'s `include_str!` paths, [`antt/crates/antt-elab/build.rs`](/antt/crates/antt-elab/build.rs) (asserting `../../builtin/prelude` exists and hashing it into `ANTT_SOURCE_STAMP`), [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel) (`compile_data` globs), and [`rattle/docs/REFERENCE.md:466`](/rattle/docs/REFERENCE.md#L466) in the same PR.
  - Verify mechanically that editing `antt/builtin/prelude/Axiom.antt` changes `hash_image`, `ANTT_SOURCE_STAMP`, `build/antt.hash`, and the stamps that `rattle version` is expected to print, so that `check_compiler.sh` refuses the old `build/rattle`, and triggers `antt-tests`, `bootstrap-static`, and `rattle-proofs`.
- **2. Core surface-to-tree group lowering & records (`lower.rt`, `seen.rt`, `records.rt`, `parts.rt`):**
  - Lower scoped AST declarations (functions, `data`, `record`, `mutual` blocks, `where` helpers, `pattern abbrev`, `ruleset`, `instance`/`instances`, `axiom`, `unfoldable`) into `antt-tree` groups and wire non-tactic declaration groups through `antt-refiner-decls` into `rattle/compiler/antt-kernel`.
- **3. Differential conformance & verification:**
  - Differentially lower and elaborate non-tactic `.antt` modules from `antt/lib` (including `antt/builtin/prelude/{Prim,Axiom,Derive}.antt`) vs Rust `antt`, verifying identical `antt-tree` structure, statement hashes, and `antt-kernel` admission.
  - Prove `//compiler/antt-elab-lowering/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-scope and modules: name resolution, blocks, applied modules, and exports](/quest/m4/zero-rust/native-antt-scope-and-modules.md) - produces scoped AST modules
- [Build native-Rattle antt-refiner-decls: declaration groups, derived eliminators, and match lowering](/quest/m4/zero-rust/native-antt-refiner-decls.md) - refines lowered declaration groups into kernel wire terms

## Related

- [Build native-Rattle antt-elab-matter: elaboration matter tables and value metadata](/quest/m4/zero-rust/native-antt-elab-matter.md) - extracts `matter` metadata for diagnostics and IDE
- [Build native-Rattle antt-elab-tactics-and-plugins: tactic dispatch, plugin API, and module parity](/quest/m4/zero-rust/native-antt-elab-tactics-and-plugins.md) - wires tactics and plugins atop this crate

## Hosts

- linux
- x86_64 - proves `//compiler/antt-elab-lowering/...` and runs differential single-module lowering tests
