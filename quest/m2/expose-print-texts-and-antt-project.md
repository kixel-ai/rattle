# [M] Expose session::print_texts and generated antt-project.json in rattle and dev.bzl

## Goal

Expose AnTT's existing read-back-verified plugin module printer (`antt_elab::session::print_texts`) through `rattle/compiler/antt-facade`, `rattle/compiler/antt`, `rattle theorem --emit-antt DIR`, and Bazel's `NAME.dev` / `NAME.antt` helper so humans and coding agents can run `antt lsp`, `antt info FILE` (blank-filler and lemma minimizer), `antt info FILE:L:C`, `antt report [--goals]`, `antt tokens`, `antt type`, and `antt nf --shared` directly on any Rattle crate's `specs/` and `proofs/`.

Non-goals: replacing `rattle`'s in-process proving pipeline with file-based `antt check`, building a separate Rattle-language LSP server, altering verdict bytes or proof soundness, or reprinting unchanged upstream stdlib crates (`core`/`std`) on every invocation.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ expose `session::print_texts` + generated `antt-project.json` in `rattle` and `dev.bzl` in `m2` as our highest-leverage Rattle proof-authoring dev-UX unlock, coordinating via `## Related` with PR `#50` (`antt-lsp`), PR `#52` (`antt report --goals`), PR `#84` (`spike-resident-prover-server.md`), and PR `#88` (`fail-closed-rattle-cli-and-tracking.md`) (rejected: leaving `session::print_texts` unexposed and forcing agents/users to debug proofs solely from `rattle` refusal stderr).

- **Bind `session::print_texts` in `antt-facade` and `compiler/antt`:**
  - In [`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L532-L600) (which already constructs the exact `antt::Project` + `WithPlugins` resolver used for checking), add a facade entry point calling `antt_elab::session::print_texts` ([`antt/crates/antt-elab/src/session/checks.rs`](/antt/crates/antt-elab/src/session/checks.rs#L1002)) on a selected set of target-crate generated modules (`Rattle.<crate>.{types,contracts,crate.given,crate.needs,goals,src,...}`), returning deterministic `.antt` texts plus any `incomplete`/`read_otherwise` diagnostics loudly (fail-closed if requested modules cannot be printed cleanly).
  - Bind the new FFI entry point in [`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt) (preserving `build-static.sh` / `check-static.sh` portability across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`).
- **Expose `rattle theorem --emit-antt DIR` (with `--only PREFIX` scoping):**
  - Add `--emit-antt DIR` to `rattle theorem` ([`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L315-L410)), requiring `--trial` (or refusing emission alongside production verdict outputs) so normal proved builds stay untouched.
  - Because `print_texts` runs single-threaded and elaborates printed modules (see [`antt/docs/printing-what-was-built.md`](/antt/docs/printing-what-was-built.md)), emit ONLY the target crate's generated plugin modules (honoring `--only PREFIX` when set so single-function dumps finish in seconds) and mount logic libraries + upstream crate `.iantt`/specs directly in `DIR/antt-project.json` rather than reprinting `core`/`std`.
  - Write `DIR/antt-project.json` pointing the target crate's `specs/` and `proofs/` mounts at the live workspace directories (with generated modules under `DIR/generated/`) so `antt lsp`, `antt info`, `antt report`, `antt tokens`, `antt type`, and `antt nf --shared` work immediately on live edits in `specs/` and `proofs/`.
- **Wire Bazel dev helper & update docs:**
  - Forward `--emit-antt DIR` through `NAME.dev` in [`rattle/bazel/dev.bzl`](/rattle/bazel/dev.bzl) (and optionally add a convenience `NAME.antt` runnable target or documented `bazel run //pkg:crate.dev -- --emit-antt .tmp/antt --only foo` command).
  - Update [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L257-L258) (which currently states AnTT's `info`, `type`, and `nf` cannot be used on Rattle crates) and [`antt/docs/tooling.md`](/antt/docs/tooling.md).
- **Verification & bootstrap:**
  - Add an end-to-end integration test running `rattle theorem --trial --emit-antt <dir>` on a multi-crate Rattle test program, then running `antt check <dir>`, `antt info <dir>/...`, `antt report <dir>`, and `antt tokens <dir>/...` and confirming exit 0 with matching goals/types (plus a test verifying `antt info` fills a `_` blank in a Rattle `proofs/*.antt` file).
  - Verify `bootstrap-static` (`CARGO_BUILD_JOBS=1 rattle/bootstrap/check-static.sh`) stays green, rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - PR `#52` adds `antt report --goals`, which immediately works on emitted Rattle `antt-project.json` directories
- [Upgrade AnTT tactics, refusal diagnostics, core lemmas, macOS limits, and LSP](/quest/m2/antt-tactics-and-refusal-ergonomics.md) - PR `#50` fixes `antt-lsp` issues that benefit Rattle crates once `antt-project.json` is emitted
- [Spike resident query-driven proving server and unified JSON-RPC surface](/quest/m2/spike-resident-prover-server.md) - complementary interactive proving ergonomics
- https://github.com/kixel-ai/rattle/pull/88 - `fail-closed-rattle-cli-and-tracking.md` also updates `rattle` CLI flag validation (`--trial` / `--only`) and `antt-facade-and-host-isolation.md` touches `antt-facade`

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle`, runs end-to-end `rattle --emit-antt` + `antt info`/`report` tests, and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
- macos - verifies `bootstrap-static` portability for the new `antt-facade` export
