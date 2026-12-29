# [S] Wire antt/lib/solver as //antt:solver in //bazel:logic and quest.toml

## Goal

Expose AnTT's existing zero-axiom reflective solver library ([`antt/lib/solver/`](/antt/lib/solver/)) to every Rattle crate's `specs/` and `proofs/` as `solver` (`//antt:solver` mounted in `//bazel:logic`), and gate it in [`quest.toml`](/quest.toml) `[tests.antt-tests]`—giving Rattle proofs immediate access to `ring`, `field`, `field_simp`, `ideal`, `linarith`, `nlinarith`, `normal`, `NormNum`, `tauto`, `order`, and `positivity` with zero axioms, zero `rattle/build/rattle` rebuild, and zero bootstrap migration.

Non-goals: mounting `//antt:solver` into `//bazel:stated_logic` (which would alter `compiler_hashes` and require rebuilding `rattle/build/rattle`), mounting axiomatic `//antt:reals_classical` into `//bazel:logic`, or rewriting existing stdlib proofs to use `solver`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ wire `antt/lib/solver` as `//antt:solver` into `//bazel:logic` (not `:stated_logic`) and `quest.toml` in `m1` because `antt/lib/solver` already passes `antt`'s zero-axiom `project_gate` and requires zero compiler/bootstrap rebuild (rejected: deferring until after `m2` PRs drain; mounting into `:stated_logic`).

- **Expose `//antt:solver` in Bazel and logic mounts:**
  - Add `antt_own_library(name = "solver", folder = "lib/solver", deps = [":native"])` to [`rattle/antt/BUILD.bazel`](/rattle/antt/BUILD.bazel) (matching `:text` and `:reals`; `antt/lib/solver/antt-project.json` depends only on `std` and `native` with `"native-extensions": ["nat"]` and zero `"axioms"`).
  - Mount `"//antt:solver": "solver"` in `logic(name = "logic", base = ":stated_logic", ...)` in [`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel#L101-L110) — **not** in `:stated_logic`, so `compiler_hashes` ([`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel#L90-L95)), `hash_logic()` ([`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L127)), and `KnownLogic::new` ([`rattle/compiler/proving/known-logic/src/lib.rt`](/rattle/compiler/proving/known-logic/src/lib.rt#L50-L72)) remain unchanged and existing `rattle/build/rattle` binaries accept `solver` directly into `//bazel:checked_logic`.
  - Add `solver` to the mount-detection regex in [`rattle/bootstrap/mounts/generate.sh`](/rattle/bootstrap/mounts/generate.sh#L142) (`std|native|text|reals|solver|...`; line 87 already discovers `antt/lib/solver/antt-project.json`).
- **Gate `antt/lib/solver` in `quest.toml` and add a Rattle proof test:**
  - Add `"$CARGO_TARGET_DIR/release/antt" check ../antt/lib/solver` (and `../antt/lib/solver/examples`) to `[tests.antt-tests]` in [`quest.toml`](/quest.toml#L40-L43).
  - Add a focused Rattle proof test under `rattle/tests/prover/` importing `solver` (`Ring`, `Linarith`, `NormNum`, `Order`, `Tauto`) inside a crate's `proofs/` and proving non-trivial arithmetic/ring/order goals with zero axioms.
- **Verification:**
  - Run `quest test` (`antt-tests`, `reference-check`) on Linux and verify `bazel build //antt:solver //bazel:checked_logic` plus the new Rattle `solver` proof test pass on `x86_64-linux` with zero axioms and without needing to rebuild `rattle/build/rattle`.
  - Confirm `rattle/docs/REFERENCE.md` and `skills/rattle/` (via [`/quest/m1/docs-and-skills-truthfulness-upgrade.md`](/quest/m1/docs-and-skills-truthfulness-upgrade.md)) stay aligned on importing `solver.*`.

## Related

- [Fix documentation and skill contradictions and document buried Rattle and AnTT features](/quest/m1/docs-and-skills-truthfulness-upgrade.md) - documents `solver.*` in `rattle/docs/` and `skills/`
- [Upgrade AnTT tactics, refusal diagnostics, core lemmas, macOS limits, and LSP](/quest/m2/antt-tactics-and-refusal-ergonomics.md) - sibling AnTT library and tactic improvements

## Hosts

- linux
- x86_64 - runs `bazel build //antt:solver //bazel:checked_logic` and the Rattle `solver` proof test
