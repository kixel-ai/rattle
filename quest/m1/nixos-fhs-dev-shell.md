# [M] Provide a canonical Nix flake and Linux FHS dev environment

## Goal

Provide a single canonical tracked Nix flake (`flake.nix`) and Linux FHS wrapper (`rattle-fhs`) for `kixel-ai/rattle` that supplies the FHS toolchain and glibc paths `rattle` and `bazel` require on NixOS, preserves host Cargo config (`mbx`, `debug = false`, `incremental = false`) and `/etc/bazel.bazelrc`, uses canonical Bazel output roots (never `<worktree>/.tmp/bazel*`), and works seamlessly with `.githooks/pre-push`, `quest gate`, and non-NixOS hosts (`desktop`, `fedora`, `aarch64-darwin`) so agents stop creating ad-hoc `.tmp/fhs*` wrappers.

Non-goals: pure-Nix Bazel / `@rules_rust` rewrites removing FHS entirely (can follow later if ever needed), editing `AGENTS.md` (leave agent rules untouched; document in `rattle/README.md` and `quest.toml`), or modifying `.githooks/pre-push` (owned by `quest`).

## Plan

Decided 2026-12-28 (triage, `/quest-import`): ✅ add a tracked root `flake.nix` + `flake.lock` with a plain `mkShell` default `devShell` and a Linux-only `buildFHSEnv` wrapper (`rattle-fhs`) wired into `quest.toml` on NixOS, omitting `AGENTS.md` edits in favor of `rattle/README.md` and `quest.toml` comments (rejected: plain `scripts/fhs.sh` without Nix pinning/Harmonia caching; pure-Nix Bazel/`@rules_rust` rewrite due to high upfront churn; dotfiles-only fix because toolchain pins are repo-specific; `buildFHSEnv.env` directly as `devShells.default` because it traps `quest gate`/`systemd-run` inside `bwrap` and breaks `aarch64-darwin`).

- **Root cause:**
  - `kixel-ai/rattle` has no root `flake.nix` ([`quest.toml`](/quest.toml#L2)), while [`rattle/.bazelrc`](/rattle/.bazelrc#L5) sets `--incompatible_strict_action_env` (stripping `NIX_LD`/`NIX_LD_LIBRARY_PATH` and resetting `PATH`), [`rattle/MODULE.bazel`](/rattle/MODULE.bazel#L19-L47) fetches dynamically-linked glibc `nightly/2026-08-15` Rust toolchains (`-Clink-arg=-fuse-ld=bfd`), [`antt/rust-toolchain.toml`](/antt/rust-toolchain.toml#L6-L9) pins `nightly-2026-08-15` (`clippy`, `rustfmt`), and [`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L1), [`rattle/bootstrap/for-musl.sh`](/rattle/bootstrap/for-musl.sh#L1), [`rattle/bootstrap/check-steps.sh`](/rattle/bootstrap/check-steps.sh#L1), [`rattle/bootstrap/mounts/generate.sh`](/rattle/bootstrap/mounts/generate.sh#L1), [`rattle/reference/mounts/generate.sh`](/rattle/reference/mounts/generate.sh#L1), [`rattle/reference/stage0/check-library.sh`](/rattle/reference/stage0/check-library.sh#L1), [`rattle/reference/stage0/stage0.sh`](/rattle/reference/stage0/stage0.sh#L1), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L249-L251), and [`rattle/bootstrap/build-static.sh`](/rattle/bootstrap/build-static.sh#L49-L52) assume `#!/bin/bash` and `env -i`.
  - Ad-hoc `.tmp/fhs*` scripts on NixOS broke host Cargo config (`~/.cargo/config.toml` with `mbx`, `debug = false`), hid `/etc/bazel.bazelrc` (`startup --max_idle_secs=300`), and spilled 137 GiB of `<worktree>/.tmp/bazel*` roots across worktrees.
- **Flake architecture (`flake.nix`, `flake.lock`):**
  - Keep `devShells.<system>.default` as a lightweight `pkgs.mkShell` across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` — **not** `buildFHSEnv.env` directly. [`.githooks/pre-push`](/.githooks/pre-push#L18-L20) automatically runs `exec nix develop --command env MBX_LEARNED_INCREMENTAL=false quest test --tier gate` whenever a root `flake.nix` exists; a plain `mkShell` keeps `quest gate` (`systemd-run --user`) outside `bwrap`, prevents Linux-only `buildFHSEnv` evaluation errors on `aarch64-darwin`, and avoids unnecessary `bwrap` nesting on non-NixOS Linux (`desktop`, `fedora`).
  - On Linux (`x86_64-linux`, `aarch64-linux`), define a declarative `pkgs.buildFHSEnv` wrapper exposed as `packages.<system>.fhs`, `apps.<system>.fhs`, and a `rattle-fhs` command inside `devShells.<system>.default` (setting an env guard such as `RATTLE_IN_FHS=1` inside the sandbox so nested calls avoid double-wrapping `bwrap`). Supply the pinned tooling and glibc FHS paths required by Bazel, Cargo, AnTT, and Rattle bootstrap: `gcc`, `binutils` (`ld.bfd`, `strings`), glibc FHS loader/libs, `bash` (`/bin/bash`), GNU `coreutils`, `util-linux` (`flock`), `python3`, `bazelisk`, `git`, `pkg-config`, `diffutils`, `gnugrep`, `gnused`, `findutils`, `gawk`, `gzip`, `tar`, and the pinned `nightly-2026-08-15` Rust toolchain (`clippy`, `rustfmt`, plus the `x86_64-unknown-linux-musl` target on `x86_64-linux`, e.g. via `rust-overlay` or nixpkgs equivalent).
  - On `aarch64-darwin`, provide a clean `mkShell` with `bazelisk` and the pinned `nightly-2026-08-15` Rust toolchain (no Linux-only `buildFHSEnv`).
- **Preserve host Cargo config, `/etc/bazel.bazelrc`, and canonical Bazel roots:**
  - Do **not** set a private `CARGO_HOME`, override `HOME`, or strip `RUSTC_WRAPPER` inside `rattle-fhs`, so host `~/.cargo/config.toml` (`mbx`, `incremental = false`, `debug = false`, `BASH_ENV = ""`) works automatically inside FHS.
  - Expose `/etc/bazel.bazelrc` inside the FHS mount namespace (explicitly bind `/etc/bazel.bazelrc` / resolved `/etc/static/bazel.bazelrc` when present on the host) so host Bazel startup options (`startup --max_idle_secs=300`) remain active.
  - Keep Bazel's canonical user output root (`~/.cache/bazel`, aligned with [`/quest/m1/bound-bazel-output-footprint.md`](/quest/m1/bound-bazel-output-footprint.md)) — never pass `--output_user_root=<worktree>/.tmp/bazel*`.
  - Validate Bazel execution inside `rattle-fhs` with [`rattle/.bazelrc`](/rattle/.bazelrc#L5) (`--incompatible_strict_action_env`) and `bwrap` user namespaces on NixOS (`azure-x64`): confirm whether Bazel's `linux-sandbox` nests cleanly inside `buildFHSEnv` and handle any namespace/mount constraint cleanly inside `rattle-fhs` without weakening non-NixOS behavior.
- **`quest.toml` integration and documentation:**
  - Wire [`quest.toml`](/quest.toml) tasks so on NixOS (`/etc/NIXOS` present and not already inside `rattle-fhs`), tasks that need FHS (`rattle-proofs`, `reference-check`, `bootstrap-static`, and `antt-tests` as needed) execute transparently through `rattle-fhs` (when available on `PATH` inside `nix develop`), while remaining a direct host pass-through on non-NixOS Linux (`desktop`, `fedora`) and macOS (`mini`). Keep `quest.toml` `nix = false` (or update carefully only for tasks verified under `nix develop` + `quest test` without breaking non-Nix hosts) and update [`quest.toml`](/quest.toml#L2)'s header comment to document the canonical flake/FHS behavior.
  - Document `nix develop`, `rattle-fhs`, and `nix run .#fhs -- <cmd>` in [`rattle/README.md`](/rattle/README.md) (do **not** edit `AGENTS.md`).
- **Verification:**
  - On `x86_64-linux` NixOS (`azure-x64`): verify `nix flake check`, `nix develop --command quest check`, `nix develop --command env MBX_LEARNED_INCREMENTAL=false quest test --tier gate` (matching [`.githooks/pre-push`](/.githooks/pre-push#L18-L20)), `rattle-fhs -- cargo --version`, `rattle-fhs -- test -r /etc/bazel.bazelrc`, host `~/.cargo/config.toml` (`mbx`) preservation, canonical `~/.cache/bazel` usage with zero `<worktree>/.tmp/bazel*` roots, and `quest test --only antt-tests`, `quest test --only bootstrap-static`, `quest test --only reference-check`, plus a Bazel build (`bazel build //library/core` or `rattle-proofs`) inside the canonical FHS environment.
  - Verify `aarch64-darwin` (`mini`) `flake.nix` evaluation / `bootstrap-static` and non-NixOS Linux (`desktop` or `fedora`) pass-through do not regress.

## Closes

- https://github.com/kixel-ai/rattle/issues/71

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` also touches `quest.toml` and `rattle/.bazelrc`
- [Bound Bazel output base footprint and avoid custom /tmp output roots](/quest/m1/bound-bazel-output-footprint.md) - canonical Bazel output-base rules (`#60`)
- [Eliminate redundant Cargo/AnTT builds in quest.toml and share build/rattle across worktrees](/quest/m1/fast-quest-gates-and-shared-rattle-cache.md) - also updates `quest.toml` task definitions

## Hosts

- linux
- x86_64 - verifies NixOS buildFHSEnv, quest.toml integration, and Bazel execution on azure-x64
- macos - verifies aarch64-darwin flake devShell and bootstrap-static portability
