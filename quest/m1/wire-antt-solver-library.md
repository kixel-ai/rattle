# [S] Wire antt/lib/solver as //antt:solver in //bazel:logic and quest.toml

## Goal

Expose AnTT's existing zero-axiom reflective solver library ([`antt/lib/solver/src/`](/antt/lib/solver/src/)) to every Rattle crate's `specs/` and `proofs/` as `solver` (`//antt:solver` mounted in `//bazel:logic`), and gate it in [`quest.toml`](/quest.toml) `[tests.antt-tests]`—giving Rattle proofs immediate access to `ring`, `field`, `field_simp`, `ideal`, `linarith`, `nlinarith`, `normal`, `NormNum`, `tauto`, `order`, and `OrderLaws` (`positive`/`positive_quotients`/`monotone`) with zero axioms, zero `rattle/build/rattle` rebuild, and zero bootstrap migration.

Non-goals: mounting `//antt:solver` into `//bazel:stated_logic` (which would alter `compiler_hashes` and require rebuilding `rattle/build/rattle`), mounting axiomatic [`antt/lib/solver/examples/`](/antt/lib/solver/examples/) or `//antt:reals_classical` into `//bazel:logic`, wiring downstream `snek` `rattle/steps.py` (cross-repo work in `kixel-ai/rattle2`), or rewriting existing stdlib proofs to use `solver`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ wire `antt/lib/solver` as `//antt:solver` into `//bazel:logic` (not `:stated_logic`) and `quest.toml` in `m1` because `antt/lib/solver` already passes `antt`'s zero-axiom `project_gate` and requires zero compiler/bootstrap rebuild (rejected: deferring until after `m2` PRs drain; mounting into `:stated_logic`).
Decided 2026-12-28 (triage, PR `#95` / `#89`): ✅ fold `https://github.com/kixel-ai/rattle/issues/89` (confirmed by downstream `moq-dev/kodecs` and `moq-dev/metrics` needs) into this quest while leaving cross-repo `snek` `rattle/steps.py` wiring to `kixel-ai/rattle2`.

- **Expose zero-axiom `//antt:solver` in Bazel and logic mounts:**
  - Distinguish zero-axiom [`antt/lib/solver/src/`](/antt/lib/solver/src/) (no `"axioms"` key in [`antt/lib/solver/antt-project.json`](/antt/lib/solver/antt-project.json#L1-L5), `"native-extensions": ["nat"]`, with symlinks dereferenced by [`rattle/bazel/lay_out.sh`](/rattle/bazel/lay_out.sh#L15-L16) and checked by `check_all_listed` in [`rattle/compiler/proving/known-logic/src/lib.rt`](/rattle/compiler/proving/known-logic/src/lib.rt#L149-L180)) from [`antt/lib/solver/examples/antt-project.json`](/antt/lib/solver/examples/antt-project.json#L1-L6) (which declares `"axioms": ["Prim.Axiom.lem"]` for `reals_classical` examples and stays outside `//antt:solver`'s `src/`).
  - Add `antt_own_library(name = "solver", folder = "lib/solver", deps = [":native"])` to [`rattle/antt/BUILD.bazel`](/rattle/antt/BUILD.bazel) (matching `:text` and `:reals`).
  - Mount `"//antt:solver": "solver"` in `logic(name = "logic", base = ":stated_logic", ...)` in [`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel#L96-L106) — **not** in `:stated_logic`. Because `:stated_logic` is untouched, `compiler_hashes` ([`rattle/bazel/BUILD.bazel`](/rattle/bazel/BUILD.bazel#L88-L93)), `hash_logic()` ([`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L120-L131)), `KnownLogic::new` ([`rattle/compiler/proving/known-logic/src/lib.rt`](/rattle/compiler/proving/known-logic/src/lib.rt#L50-L76)), and compiler/MIR hashes remain unchanged ([`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl#L132-L138), [`rattle/bazel/limits.bzl`](/rattle/bazel/limits.bzl#L40)), so existing `rattle/build/rattle` binaries accept `solver` directly into `//bazel:checked_logic` while invalidating `logic.hashes`, `checked_logic`, and proof-step `KnownLogic` stamps (expected).
  - Add `solver` to the mount-detection regex in [`rattle/bootstrap/mounts/generate.sh`](/rattle/bootstrap/mounts/generate.sh#L144) (`std|native|text|reals|solver|...`; [`generate.sh`](/rattle/bootstrap/mounts/generate.sh#L86) already discovers `antt/lib/solver/antt-project.json`).
- **Gate `antt/lib/solver` in `quest.toml` and add a Rattle proof test:**
  - Add `"$CARGO_TARGET_DIR/release/antt" check ../antt/lib/solver` (and `../antt/lib/solver/examples`, checked separately as its own axiomatic examples project) to `[tests.antt-tests]` in [`quest.toml`](/quest.toml#L40-L43).
  - Add a focused Rattle proof test under `rattle/tests/prover/` importing `solver` (`Ring`, `Linarith`, `NormNum`, `Order`, `OrderLaws` with `positive`/`positive_quotients`/`monotone`, and `Tauto`, per [`antt/lib/solver/src/Lib.antt`](/antt/lib/solver/src/Lib.antt#L1-L36) and [`antt/lib/README.md`](/antt/lib/README.md#L247)) inside a crate's `proofs/` and proving non-trivial arithmetic/ring/order/sign goals with zero axioms.
- **Verification:**
  - Run `quest test` (`antt-tests`, `reference-check`) on Linux and verify `bazel build //antt:solver //bazel:checked_logic` plus the new Rattle `solver` proof test pass on `x86_64-linux` with zero axioms and without needing to rebuild `rattle/build/rattle`.
  - Update [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L552) and `skills/rattle/` to document pre-mounted `solver.*` (noting downstream `snek` `rattle/steps.py` wiring belongs in `kixel-ai/rattle2`).

## Closes

- [#89](https://github.com/kixel-ai/rattle/issues/89)

## Related

- [Upgrade AnTT tactics, refusal diagnostics, core lemmas, macOS limits, and LSP](/quest/m2/antt-tactics-and-refusal-ergonomics.md) - sibling AnTT library and tactic improvements

## Hosts

- linux
- x86_64 - runs `bazel build //antt:solver //bazel:checked_logic` and the Rattle `solver` proof test
