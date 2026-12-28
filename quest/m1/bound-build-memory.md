# [S] Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml

## Goal

Eliminate build-system OOM kills and swap exhaustion when running `rattle` builds, tests, and bootstraps on 60 GiB Linux workstations (`desktop`, `fedora`) and inside cgroup-capped scopes (`quest-gate-*.scope`, `t3code-*.scope`), without changing compiler/library/logic semantics or weakening any proof obligation.

Non-goals: reducing single-process prover term memory (tracked in [`/quest/m2/prover-memory-scaling-and-gat-proofs.md`](/quest/m2/prover-memory-scaling-and-gat-proofs.md), PR `#55`), changing `quest gate` admission accounting ([`kixel-ai/quest#2886`](https://github.com/kixel-ai/quest/issues/2886)), or changing host systemd cgroup limits ([`kixel-ai/dotfiles#1939`](https://github.com/kixel-ai/dotfiles/issues/1939)).

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ combine all in-repo Bazel, Cargo, `bootstrap`, and `quest.toml` memory guardrails into one `[S]` `m1` quest (since `rattle/bazel/**` and `rattle/bootstrap/**` trigger the same `rattle-library-proofs` and `rattle-compiler-proofs` gates), with fleet-level fixes tracked as cross-repo issues [`kixel-ai/quest#2886`](https://github.com/kixel-ai/quest/issues/2886) and [`kixel-ai/dotfiles#1939`](https://github.com/kixel-ai/dotfiles/issues/1939) (rejected: splitting into two quests; minimal Cargo/`quest.toml`-only pass; filing issues only without an in-repo quest).

- **Preserve `CARGO_BUILD_JOBS` through `env -i` and serialize `quest.toml` fat-LTO `antt` builds:**
  - Forward `${CARGO_BUILD_JOBS:+"CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"}` through `env -i` in [`rattle/bootstrap/build-static.sh`](/rattle/bootstrap/build-static.sh) (`build-static.sh` currently drops `quest.toml`'s `CARGO_BUILD_JOBS=1`, spawning parallel 4–8 GiB fat-LTO `rustc` processes) and in `cargo_in_workspace()` in [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh).
  - Serialize `antt-tests`, `bootstrap-static`, and `reference-check` in [`quest.toml`](/quest.toml) (via `after = [...]` or shared release build) so `pre-push` / `quest test --tier gate` does not run three independent fat-LTO `antt` compiles in parallel from scratch. Where a `quest.toml` check only tests non-release or fast elaboration behavior and does not validate LTO output, evaluate `--config profile.release.lto=false` (keeping `overflow-checks = true` everywhere per `AGENTS.md`).
- **Bound parallelism in [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh):**
  - Cap `build_antt` parallelism (respecting `CARGO_BUILD_JOBS` / cgroup memory budget instead of spawning unbounded fat-LTO `rustc` jobs).
  - Cap `compile()` background jobs (currently spawns `source_step ... object &` / `bodies &` for every crate with no job limit) and cap `optimize()` by cgroup available memory as well as `JOBS`/`nproc` (instead of spawning up to `$(nproc)` concurrent `-O3` processes).
  - Make `compile_with_antt()` size `JOBS` from `min(MemAvailable, cgroup memory.max - memory.current)` instead of host `/proc/meminfo` alone.
  - Note overlap with open PR `#21` (`rattle/bootstrap/steps.sh`): rebase/merge cleanly against `origin/main` when implementing.
- **Bound Bazel memory, idle daemons, and thread fan-out:**
  - In [`rattle/.bazelrc`](/rattle/.bazelrc): set a short default `--max_idle_secs=300` (down from 3h) so per-worktree Bazel JVMs (0.5–3.4 GiB RSS) do not linger across worktrees or stay trapped in `t3code-*.scope`.
  - In [`quest.toml`](/quest.toml)'s `rattle-library-proofs` and `rattle-compiler-proofs` tasks: run Bazel with `--batch` (or shut down any server outside the current cgroup) so `quest gate` never sends heavy builds to a Bazel daemon living in `t3code-*.scope` (`MemoryMax=16G`), and compute `--local_ram_resources` from the cgroup's `memory.max` / `memory.high` accounting for both JVM headroom and [`rattle/bazel/proofs.bzl`](/rattle/bazel/proofs.bzl)'s ~80% reservation ratio (`_RESERVED_PERCENT = 80` and `proof_megabytes` both reserve ~4/5 of peak RSS): `min(floor((cgroup_max - 4096) * 0.8), floor(HOST_RAM * 0.35))` MB (~19,000 MB in a 27.2 GiB `quest-gate` scope on a 60 GiB host). This prevents Bazel from scheduling two large theorems (10,000 MB reserved / ~12.5 GiB peak each) concurrently, and runs any single action whose reservation exceeds the budget (such as `//compiler/cli/rattle` at `proof_megabytes = 21500`, peaking up to ~26.9 GiB before the Bazel JVM) exclusively. Measure `//compiler/cli/rattle` verdict's actual `memory.peak` on a 60 GiB host under `--batch`; if its exclusive peak plus JVM still approaches or exceeds the 27.2 GiB `quest-gate` cap (before PR `#55` reduces prover RSS), lower its `--threads` (e.g. from 12 to `_LARGE_THEOREM_THREADS` = 4, or tune `proofs.bzl` thread counts for `proof_megabytes >= 16000`) and record any remaining scope-sizing requirement on [`kixel-ai/dotfiles#1939`](https://github.com/kixel-ai/dotfiles/issues/1939).
  - In [`rattle/bazel/rules.bzl`](/rattle/bazel/rules.bzl), [`rattle/bazel/antt.bzl`](/rattle/bazel/antt.bzl), and [`rattle/bazel/antt.BUILD.bazel`](/rattle/bazel/antt.BUILD.bazel): add `resources:memory` execution requirements to `RattleObject`, `RattleBodies`, `RattleLink`, `AnttCheck`, and heavy `rust_library` targets (`antt_elab`, `antt_tactics`, `antt_refiner`) so Bazel accounts for them alongside prover actions.
  - In [`rattle/bazel/dev.bzl`](/rattle/bazel/dev.bzl): cap `--threads` (e.g. `min($(nproc), 12)` or `RATTLE_DEV_THREADS`) instead of passing raw `$(nproc)` (which spawned 110 threads on 64-core `azure-x64`).
- **Verification:**
  - Verify `CARGO_BUILD_JOBS=1 rattle/bootstrap/check-static.sh` runs at most 1 `rustc` at a time and passes on Linux and macOS (`bootstrap-static`).
  - Run `quest check` and verify `quest.toml` `pr` and `gate` tasks (`antt-tests`, `bootstrap-static`, `reference-check`, `rattle-library-proofs`, `rattle-compiler-proofs`) pass on `x86_64-linux` while measuring peak cgroup RSS (`memory.peak`) before vs after, confirming zero cgroup OOM kills and bounded peak RSS inside a 27 GiB `quest-gate` scope.
  - Confirm `rattle/bootstrap/build-static.sh` and `check-static.sh` preserve `overflow-checks = true` and portability across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`.

## Related

- [Selectively land and re-prove `origin/perf` prover, driver, CLI, and bootstrap speedups](/quest/m1/prover-and-cli-perf.md) - open PR `#21` also modifies `rattle/bootstrap/steps.sh`
- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - open PR `#55` reduces single-process prover RSS
- [`kixel-ai/quest#2886`](https://github.com/kixel-ai/quest/issues/2886) - `quest gate` memory budgeting for slow-ramping heavy builds on 60 GiB hosts
- [`kixel-ai/dotfiles#1939`](https://github.com/kixel-ai/dotfiles/issues/1939) - persistent Bazel servers trapped in `t3code-*.scope` (16 GiB)

## Hosts

- linux
- x86_64 - runs `rattle-library-proofs`, `rattle-compiler-proofs`, `reference-check`, and `bootstrap` RSS measurements
- macos - verifies `bootstrap/check-static.sh` portability
