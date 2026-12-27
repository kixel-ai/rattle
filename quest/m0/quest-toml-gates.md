# [S] Add path-scoped AnTT, bootstrap, and Rattle proof gates to quest.toml

## Goal

Expand [`quest.toml`](/quest.toml) with fast, path-scoped `quest test` gates covering AnTT Rust crates, static bootstrap portability, the reference frontend, and Rattle library/compiler proofs so `quest test` catches regressions locally on every PR (while keeping `[repo] ci = false`).

Non-goals: running a 4–6 hour from-scratch `./bootstrap.sh` on every PR, or enabling GitHub Actions CI on PR branches.

## Plan

- Add path-scoped `quest.toml` tasks (with `nix = false`, since this repo has no root `flake.nix`) with complete input scopes, clear tiers, and host constraints:
  - `antt-tests` (`tier = "pr"`, paths `antt/crates/**`, `antt/kernels/**`, `antt/Cargo.*`, `antt/lib/**`, `antt/port/seplogic/**`, `antt/port/collections/**`): run `cargo test --release` for `antt-appendvec`, `antt-judge`, and `antt-elab` artifact/build-id tests, plus `antt check` on `antt/lib`, `antt/lib/reals`, and `antt/port/seplogic`.
  - `bootstrap-static` (`tier = "pr"`, paths `rattle/bootstrap/build-static.sh`, `rattle/bootstrap/check-static.sh`, `rattle/bootstrap/steps.sh`, `rattle/bootstrap/image/allocator.rs`, `rattle/bootstrap/image/static/**`, `rattle/compiler/antt-facade/**`, `antt/crates/**`, `antt/kernels/**`, `antt/Cargo.*`): run `rattle/bootstrap/check-static.sh` (works natively on `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`).
  - `reference-check` (`tier = "pr"`, paths `rattle/reference/**`, `rattle/logic/**`, `antt/lib/**`, `rattle/library/{core,os,std}/src/**`, `rattle/bootstrap/backend/**`, `rattle/compiler/limits/src/**`, `rattle/compiler/syntax/src/**`, `rattle/compiler/backend/x86/assembler/src/instruction.rt`, `rattle/bootstrap/mounts/**`, `rattle/bootstrap/steps.sh`): run [`rattle/reference/check.sh`](/rattle/reference/check.sh)'s steps (`mounts/generate.sh --check`, `bootstrap/mounts/generate.sh`, `stage0/check-library.sh`, `bootstrap/check-steps.sh`, `antt check .`, and `antt check stage0/src`), leaving out only the 256 GiB `bootstrap/proof` check.
  - `rattle-library-proofs` (`tier = "gate"`, `x86_64-linux`, paths `rattle/library/**`, `rattle/logic/**`, `rattle/compiler/**`, `antt/crates/**`, `antt/kernels/**`, `antt/lib/**`, `antt/port/seplogic/**`, `antt/port/collections/**`): verify `rattle/build/rattle` exists and matches the current tree's compiler/AnTT/logic hashes (refusing a stale prebuilt binary with actionable instructions to run `./bootstrap.sh build/rattle` whenever AnTT, the compiler, or logic changed, rather than silently proving with an outdated binary or triggering a 4–6 hour from-scratch bootstrap), then prove `library/{core,os,access,heap,global,alloc,std}` via Bazel.
  - `rattle-compiler-proofs` (`tier = "gate"`, `x86_64-linux`, paths `rattle/compiler/**`, `rattle/library/**`, `rattle/logic/**`, `antt/crates/**`, `antt/kernels/**`, `antt/lib/**`, `antt/port/seplogic/**`, `antt/port/collections/**`): enforce the same non-stale `rattle/build/rattle` check and run `bazel test //compiler:proved //compiler:verdicts`.
- Verify `quest check` and `quest test --tier gate --json` validate all tasks cleanly, and run `quest test --only antt-tests --only bootstrap-static` natively to confirm green execution.

## Hosts

- linux
- x86_64 - validates full quest.toml including x86-64 Rattle proof targets
- aarch64 - validates `antt-tests` and `bootstrap-static`
- macos - validates Darwin `bootstrap-static`
