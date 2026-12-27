# [S] Add path-scoped AnTT, bootstrap, and Rattle proof gates to quest.toml

## Goal

Expand [`quest.toml`](/quest.toml) with fast, path-scoped `quest test` gates covering AnTT Rust crates, static bootstrap portability, the reference frontend, and Rattle library/compiler proofs so `quest test` catches regressions locally on every PR (while keeping `[repo] ci = false`).

Non-goals: running a 4–6 hour from-scratch `./bootstrap.sh` on every PR, or enabling GitHub Actions CI on PR branches.

## Plan

- Add path-scoped `quest.toml` tasks (with `nix = false`, since this repo has no root `flake.nix`) with clear tiers and host constraints:
  - `antt-tests` (`tier = "pr"`, paths `antt/crates/**`, `antt/kernels/**`, `antt/Cargo.*`): run `cargo test --release` for `antt-appendvec`, `antt-judge`, and `antt-elab` artifact/build-id tests, plus `antt check` on `antt/lib`, `antt/lib/reals`, and `antt/port/seplogic`.
  - `bootstrap-static` (`tier = "pr"`, paths `rattle/bootstrap/build-static.sh`, `rattle/bootstrap/check-static.sh`, `rattle/bootstrap/image/static/**`, `rattle/compiler/antt-facade/**`, `antt/crates/**`): run `rattle/bootstrap/check-static.sh` (works natively on `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`).
  - `reference-check` (`tier = "pr"`, paths `rattle/reference/**`): run `antt check` on `rattle/reference` using the built `antt` binary.
  - `rattle-library-proofs` (`tier = "gate"`, `x86_64-linux`, paths `rattle/library/**`, `rattle/logic/**`): check `library/{core,os,access,heap,global,alloc,std}` proofs via Bazel when `rattle/build/rattle` is present (and fail with a clear actionable error naming how to provide `rattle/build/rattle` rather than triggering a 4–6 hour bootstrap implicitly).
  - `rattle-compiler-proofs` (`tier = "nightly"` or targeted `gate` on `rattle/compiler/**`, `x86_64-linux`): run `bazel test //compiler:proved //compiler:verdicts` (or affected compiler crate proof targets).
- Verify `quest check` and `quest test --tier gate --json` validate all tasks cleanly, and run `quest test --only antt-tests --only bootstrap-static` natively to confirm green execution.

## Hosts

- linux
- x86_64 - validates full quest.toml including x86-64 Rattle proof targets
- aarch64 - validates `antt-tests` and `bootstrap-static`
- macos - validates Darwin `bootstrap-static`
