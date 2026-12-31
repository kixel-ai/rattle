# [M] Close quest.toml verification blind spots and mechanize AnTT profile invariants

## Goal

Eliminate the silent verification gaps between [`AGENTS.md`](/AGENTS.md) and [`quest.toml`](/quest.toml): enforce `overflow-checks = true` in `antt/kernels/judge` and `debug_assertions` in `antt/crates/antt-appendvec` mechanically (removing prose reliance), expand `[tests.antt-tests]` beyond 3/22 crates to run full `antt/devloop.sh --landing` plus a path-scoped differential-oracle gate, expand `[tests.rattle-proofs]` (`full_gate_targets` in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh)) to run `//compiler:runs` and core `//tests/{prover,unproved,rules,config}/...`, and add an automated pre-PR seed bootstrap compatibility check.

Non-goals: duplicating [PR `#104`](https://github.com/kixel-ai/rattle/pull/104) (which wires `recursion-audit`, `stack_test`, and `rattle_format --check`), duplicating PR `#131` ([`/quest/m2/fail-closed-bazel-and-compiler-stamps.md`](/quest/m2/fail-closed-bazel-and-compiler-stamps.md), which removes `proves_on_build = False` and adds `rattle version`), duplicating `#122`'s GitHub merge-queue workflow, or running slow `recheck.sh` / `//examples/...` on every local push (tracked in [`/quest/m2/frontend-backend-differential-oracles-and-recheck.md`](/quest/m2/frontend-backend-differential-oracles-and-recheck.md)).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ close `quest.toml`'s AnTT and Rattle verification blind spots and turn `AGENTS.md`'s AnTT Cargo profile rules into mechanical assertions in `m1` (rejected: leaving `[tests.antt-tests]` at 3/22 crates and keeping `overflow-checks`/`debug-assertions` as prose only).

- **Mechanize AnTT Cargo profile invariants ([`antt/kernels/judge/src/door.rs`](/antt/kernels/judge/src/door.rs), [`antt/crates/antt-appendvec/src/lib.rs`](/antt/crates/antt-appendvec/src/lib.rs), [`AGENTS.md`](/AGENTS.md)):**
  - Port [`antt/kernels/proved/src/lib.rs:170-188`](/antt/kernels/proved/src/lib.rs#L170-L188)'s `OVERFLOW_PANICS` startup assertion into `antt/kernels/judge` (`Kernel::open` / `door.rs`, beside [`antt/kernels/judge/src/lib.rs:7-8`](/antt/kernels/judge/src/lib.rs#L7-L8)'s existing `panic = "abort"` `compile_error!`) so no host build can ever run the fast kernel with wrapping arithmetic.
  - Add a `#[cfg(not(debug_assertions))] compile_error!(...)` (or equivalent build-time guard matching [`rattle/bootstrap/image/Cargo.toml:35-37`](/rattle/bootstrap/image/Cargo.toml#L35-L37) and [`rattle/bootstrap/image/static/Cargo.toml:26-28`](/rattle/bootstrap/image/static/Cargo.toml#L26-L28)) in `antt/crates/antt-appendvec/src/lib.rs` so `package.antt-appendvec.debug-assertions = true` is enforced mechanically across all workspaces.
  - Add negative build tests verifying that disabling `overflow-checks` panics/fails in `antt-judge` and disabling `debug-assertions` fails compilation in `antt-appendvec`.
- **Close `[tests.antt-tests]` 3/22 crate blind spot ([`quest.toml:17-47`](/quest.toml#L17-L47), [`antt/devloop.sh:36-38`](/antt/devloop.sh#L36-L38)):**
  - Today `[tests.antt-tests]` runs only 3 of 22 AnTT crates (`antt-appendvec`, `antt-judge`, `antt-elab --lib -- artifact::`, and 2 single tests in `antt`) out of 9,424 `#[test]`s across `antt/crates/*` and `antt/kernels/*`, skipping `antt-proved`, `antt-terms`, `antt-refiner`, `antt-tactics`, `antt-matches`, `antt-values`, `antt-core`, `clippy -D warnings`, and 11/12 differential oracles.
  - Upgrade `[tests.antt-tests]` to run `unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS && FMT_CHECK=1 antt/devloop.sh --landing` (unsetting `RUSTFLAGS` is mandatory because [`quest.toml:37`](/quest.toml#L37) exports it and [`antt/devloop.sh:41-43`](/antt/devloop.sh#L41-L43) exits 2 whenever `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` is set; coordinate with [`/quest/m1/fix-antt-devloop-fail-open-and-races.md`](/quest/m1/fix-antt-devloop-fail-open-and-races.md) and PR `#62`'s memory bounds) — or full workspace `cargo test` + `clippy -D warnings` + `antt-proved` + `antt/lib`/`port` checks — bounded within cgroup memory limits.
  - Add a path-scoped `[tests.antt-oracles]` task triggered by edits to AnTT cache, concurrency, kernel, or resource-limit crates (`antt/crates/antt-elab/src/{cache,session,artifact}*`, `antt/kernels/**`, `antt/crates/antt-meter/**`, `antt/crates/antt-process-sys/**`) that runs the differential oracle suite listed in [`antt/devloop.sh:36-38`](/antt/devloop.sh#L36-L38) (`schedule_oracle`, `incremental_oracle`, `parallel_oracle`, `walks_oracle`, `surface_steps_oracle`, `one_session_oracle`, `library_session_oracle`).
- **Expand `[tests.rattle-proofs]` and mechanize pre-PR seed checks ([`scripts/rattle-proofs.sh:532-537`](/scripts/rattle-proofs.sh#L532-L537), [`quest.toml`](/quest.toml), [`rattle/compiler/BUILD.bazel:415`](/rattle/compiler/BUILD.bazel#L415)):**
  - Add `//compiler:runs` (67 `rattle_test` targets on `main`) and `//tests/prover/...`, `//tests/unproved/...`, `//tests/rules/...`, `//tests/config/...` to `full_gate_targets` in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh) (keeping memory bounded with `--batch` and `scripts/rattle-proofs.sh`'s `--local_resources=memory=<MB>` budget, after [`#179`](https://github.com/kixel-ai/rattle/issues/179) `owed_test` lands — PR `#128` broke `//tests/prover:owed_test` on `main` and poisoned subsequent merge-queue batches because `full_gate_targets` omitted `//tests/...`, and run `52853385045` similarly caught a `//tests/unproved:refusals_test` regression). Note that `//compiler:runs` only includes `rattle_test` targets — omitting 68 non-`rattle_test` `program_test`/`logic_test`/`errors_test`/`sh_test` targets (plus 204 `printing_test` targets and 1 manual `with_sources_test`) under `//compiler/...`, of which the 4 `crate_loader`/cases targets are gated by [`/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md`](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md).
  - Add a lightweight pre-PR seed compatibility check (wired into `reference-check` or a dedicated fast `bootstrap-compat` script) that detects new `core` intrinsics or CLI option breaks relative to `rattle/bootstrap/README.md`'s migration table and fails loudly unless a migration entry is documented and verified.
- **Verification:**
  - Verify negative tests for `antt-judge` (`overflow-checks=false`) and `antt-appendvec` (`debug-assertions=false`).
  - Rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) since `antt/` changes, and run full `quest test --tier gate` + `quest test --tier pr` (`antt-tests`, `antt-oracles`, `bootstrap-static`, `reference-check`, `rattle-proofs`) on Linux and `bootstrap-static` on macOS.

## Required

- [Enforce Allows.antt literal-list contract and fix //tests/prover:owed_test](/quest/m1/fix-owed-test-allows-table-contract.md) - repairs `//tests/prover:owed_test` on `main` before gating `//tests/prover/...` in `full_gate_targets`

## Related

- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - sibling `m1` `scripts/rattle-proofs.sh` and `quest.toml` merge-queue throughput quest
- [Run cfg erasure in crate_loader and gate compiler cases_test targets](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md) - fixes `crate_loader` `cfg` erasure and gates the 4 `cases_test`/`bare_test` targets (omitted from `//compiler:runs`) fail-closed in `quest.toml`
- [Fix antt/devloop.sh fail-open lane limit, pruning races, and cgroup/end-to-end verification](/quest/m1/fix-antt-devloop-fail-open-and-races.md) - hardens `antt/devloop.sh` before wiring it into `quest.toml`
- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` bounds Bazel/Cargo memory in `quest.toml`
- [Fix Bazel NixOS portability, prover thread scheduling, hosted processor forwarding, baseline --notes, and gate paths](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - closes `quest.toml` path-trigger gaps
- [Wire recursion-audit, stack_test, and rattle_format --check](https://github.com/kixel-ai/rattle/pull/104) - PR `#104` adds `recursion-audit` and `stack_test` to `quest.toml`
- [Enforce fresh compiler stamps, complete SOURCE_HASH, and non-skipping Bazel proof rules](/quest/m2/fail-closed-bazel-and-compiler-stamps.md) - open PR `#131` removes `proves_on_build = False` and adds `rattle version`
- [Add frontend/backend and x86-model differential oracles plus automated recheck.sh KERNEL=both](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) - sibling deep-assurance oracle quest

## Hosts

- linux
- x86_64 - runs `antt-tests`, `antt-oracles`, seeded bootstrap, and expanded `rattle-proofs`
- macos - verifies `bootstrap-static` with the new `antt-judge`/`antt-appendvec` assertions
