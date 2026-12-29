# [M] Expose session::print_texts and generated antt-project.json in rattle and dev.bzl

## Goal

Expose AnTT's existing read-back-verified plugin module printer (`antt_elab::session::print_texts`) through `rattle/compiler/antt-facade`, `rattle/compiler/antt`, `rattle theorem --emit-antt DIR`, and Bazel's `NAME.dev` / `NAME.antt` helper so humans and coding agents can run `antt lsp`, `antt info FILE` (elaborated `_`/implicit blank-filler with kernel-equivalence-verified `edits`, [`antt/docs/tooling.md`](/antt/docs/tooling.md#L74-L102)), `antt info FILE:L:C`, per-declaration `antt report FILE.antt` (for `steps.phases`, `steps.spent.{unfolded,tactic_calls,solved_late}`, and `memory.*`, including `default_tactic` obligations in generated `answers`), `antt report [--goals] DIR`, `antt tokens`, `antt type`, `antt nf --shared`, and [`antt/tools/tidy/tidy.py`](/antt/tools/tidy/tidy.py) directly on any Rattle crate's `specs/` and `proofs/`.

Non-goals: replacing `rattle`'s in-process proving pipeline with file-based `antt check`, adding a direct in-process `rattle theorem --report` JSON CLI flag now (deferred unless post-landing measurements on `kodecs-h264` show `--emit-antt DIR --only PREFIX` + `antt report FILE.antt` is too slow), building a separate Rattle-language LSP server, altering verdict bytes or proof soundness, or reprinting unchanged upstream stdlib crates (`core`/`std`) on every invocation.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ expose `session::print_texts` + generated `antt-project.json` in `rattle` and `dev.bzl` in `m2` as our highest-leverage Rattle proof-authoring dev-UX unlock, coordinating via `## Related` with PR `#50` (`antt-lsp`), PR `#52` (`antt report --goals`), PR `#84` (`spike-resident-prover-server.md`), and the landed PR `#88` quests (`fail-closed-rattle-cli-and-tracking.md`, `antt-facade-and-host-isolation.md`) (rejected: leaving `session::print_texts` unexposed and forcing agents/users to debug proofs solely from `rattle` refusal stderr).
Decided 2026-12-28 (maintainer, `/quest-import` `#90`): ✅ fold `https://github.com/kixel-ai/rattle/issues/90` into this quest and defer any direct in-process `rattle theorem --report` CLI flag unless post-landing measurements on `kodecs-h264` show `--emit-antt DIR --only PREFIX` + `antt report FILE.antt` is too slow (rejected: splitting a separate `[M]` quest now to extract `antt-cli`'s JSON serializer and add `serde_json` to `rattle/bootstrap/image`, or exposing via PR `#84`'s RPC spike which declined to productize RPC).

- **Bind `session::print_texts` in `antt-facade` and `compiler/antt`:**
  - In [`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L532-L600) (which already constructs the exact `antt::Project` + `WithPlugins` resolver used for checking), add a facade entry point calling `antt_elab::session::print_texts` ([`antt/crates/antt-elab/src/session/checks.rs`](/antt/crates/antt-elab/src/session/checks.rs#L1002)) on a selected set of target-crate synthetic modules—`Rattle.<crate>.{types,contracts}` and `Rattle.<crate>.crate.{given,needs,invariants,answers,goals,src,...}` (per [`rattle/compiler/proving/goals/src/library.rt`](/rattle/compiler/proving/goals/src/library.rt#L12-L75), [`rattle/compiler/proving/statements/src/names.rt`](/rattle/compiler/proving/statements/src/names.rt#L15-L39), [`rattle/compiler/proving/prover/src/generated/skeletons.rt`](/rattle/compiler/proving/prover/src/generated/skeletons.rt#L87) & [`#L136-L139`](/rattle/compiler/proving/prover/src/generated/skeletons.rt#L136-L139), and [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L34))—returning deterministic `.antt` texts plus any `incomplete`/`read_otherwise` diagnostics loudly (fail-closed if requested modules cannot be printed cleanly).
  - Bind the new FFI entry point in [`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt) (preserving `build-static.sh` / `check-static.sh` portability across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`).
- **Expose `rattle theorem --emit-antt DIR` (with `--only PREFIX` scoping and `answers` support):**
  - Add `--emit-antt DIR` to `rattle theorem` ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L315-L410)), requiring `--trial` (or refusing emission alongside production verdict outputs) so normal proved builds stay untouched.
  - Because `print_texts` runs single-threaded and elaborates printed modules (see [`antt/docs/printing-what-was-built.md`](/antt/docs/printing-what-was-built.md)), emit ONLY the target crate's generated plugin modules—explicitly including `Rattle.<crate>.crate.answers` among printable generated modules under `--only PREFIX` so `kodecs`-style `default_tactic` obligations can be profiled directly with `antt report`—and mount logic libraries + upstream crate `.iantt`/specs directly in `DIR/antt-project.json` rather than reprinting `core`/`std`.
  - Write `DIR/antt-project.json` pointing the target crate's `specs/` and `proofs/` mounts at the live workspace directories (with generated modules under `DIR/generated/`) so `antt lsp`, `antt info`, `antt report`, `antt tokens`, `antt type`, `antt nf --shared`, and [`antt/tools/tidy/tidy.py`](/antt/tools/tidy/tidy.py) work immediately on live edits in `specs/` and `proofs/`.
- **Wire Bazel dev helper & update docs:**
  - Forward `--emit-antt DIR` through `NAME.dev` in [`rattle/bazel/dev.bzl`](/rattle/bazel/dev.bzl) (and optionally add a convenience `NAME.antt` runnable target or documented `bazel run //pkg:crate.dev -- --emit-antt .tmp/antt --only foo` command).
  - Update [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L355) (which currently states AnTT's `info`, `type`, and `nf` work only on an AnTT project of your own), [`skills/antt/SKILL.md`](/skills/antt/SKILL.md#L42), and [`antt/docs/tooling.md`](/antt/docs/tooling.md#L74-L102).
- **Verification & bootstrap:**
  - Add an end-to-end integration test running `rattle theorem --trial --emit-antt <dir>` on a multi-crate Rattle test program, then running:
    - `antt check <dir>`, `antt info <dir>/...`, `antt tokens <dir>/...`, and verifying `antt info <dir>/proofs/<File>.antt` computes verified blank-filling `edits` for a `_` blank in a Rattle `proofs/*.antt` file.
    - Per-declaration `antt report <dir>/proofs/<File>.antt` and `antt report <dir>/generated/.../Answers.antt` (NOT just `antt report <dir>`, which emits module-level sums only per [`antt/crates/antt-cli/src/lib.rs`](/antt/crates/antt-cli/src/lib.rs#L4312-L4430) vs [`#L228-L231`](/antt/crates/antt-cli/src/lib.rs#L228-L231) and [`antt/docs/elaborator/s7-report-and-formatter.md`](/antt/docs/elaborator/s7-report-and-formatter.md#L12-L65)), confirming exit 0 and verifying `steps.phases`, `steps.spent.{unfolded,tactic_calls,solved_late}`, and `memory.*` JSON fields.
  - Verify `bootstrap-static` (`CARGO_BUILD_JOBS=1 rattle/bootstrap/check-static.sh`) stays green, rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#90](https://github.com/kixel-ai/rattle/issues/90)

## Related

- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - PR `#52` adds `antt report --goals`, which immediately works on emitted Rattle `antt-project.json` directories
- [Upgrade AnTT tactics, refusal diagnostics, core lemmas, macOS limits, and LSP](/quest/m2/antt-tactics-and-refusal-ergonomics.md) - PR `#50` fixes `antt-lsp` issues that benefit Rattle crates once `antt-project.json` is emitted
- [Spike resident query-driven proving server and unified JSON-RPC surface](/quest/m2/spike-resident-prover-server.md) - complementary interactive proving ergonomics
- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - also updates `rattle` CLI flag validation (`--trial` / `--only`)
- [Harden antt-facade error handling, tactic capability guards, and host TCB isolation](/quest/m2/antt-facade-and-host-isolation.md) - also touches `rattle/compiler/antt-facade`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle`, runs end-to-end `rattle --emit-antt` + `antt info`/`report` tests, and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
- macos - verifies `bootstrap-static` portability for the new `antt-facade` export
