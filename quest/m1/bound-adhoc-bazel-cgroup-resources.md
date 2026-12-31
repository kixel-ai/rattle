# [S] Bound ad-hoc and gated Bazel memory to cgroup v2 limits

## Goal

Bound both ad-hoc and gated Bazel invocations running inside `quest-gate-*.scope` to their active cgroup v2 `memory.high`/`memory.max` budget (with an explicit opt-out and calibrated action memory reservations) so full multi-package `bazel test` sweeps throttle cleanly within the ~126–131 GiB gate scope without triggering collateral `systemd-oomd` kills of sibling gates.

Non-goals: hardcoding static `HOST_RAM` percentages or blind `--jobs` caps in [`rattle/.bazelrc`](/rattle/.bazelrc), changing host systemd cgroup limits ([`kixel-ai/dotfiles#2068`](https://github.com/kixel-ai/dotfiles/issues/2068)), duplicating [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md)'s Cargo/bootstrap/`startup --max_idle_secs=300` work, or configuring shared Bazel `--disk_cache` / `RATTLE_COMPILER_CACHE` defaults (owned by [`/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md`](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md)).

## Plan

Decided 2026-12-30 (triage, `/quest-import`): ✅ plan standalone `[S]` quest `quest/m1/bound-adhoc-bazel-cgroup-resources.md` for [`#178`](https://github.com/kixel-ai/rattle/issues/178) to bound ad-hoc and gated Bazel runs inside `quest-gate-*.scope` to cgroup v2 limits and audit unreserved wide-sweep actions (rejected: static `.bazelrc` percentages or blind `--jobs` caps, which break 16–60 GiB workstations or overshoot tighter cgroups; folding into [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md), which is already scoped and was previously reviewed in now-closed [PR `#62`](https://github.com/kixel-ai/rattle/pull/62) before being left open to re-apply cleanly on top of [PR `#181`](https://github.com/kixel-ai/rattle/pull/181); treating `#178` as covered by PR `#62` / PR `#181`, which miss ad-hoc `bazel test` sweeps and PR `#181`'s missing `--batch` regression; combining with [`#180`](https://github.com/kixel-ai/rattle/issues/180), which couples an internal resource guardrail to a trust-boundary cache default).

- **Do not put static memory percentages or blind `--jobs` caps in [`rattle/.bazelrc`](/rattle/.bazelrc):**
  - `.bazelrc` cannot read cgroup v2 limits. Bazel `9.3.1` ([`rattle/.bazelversion`](/rattle/.bazelversion)) computes its default local memory budget (`HOST_RAM * 0.67`) from `/proc/meminfo` (~343 GiB / 128 CPUs on a 512 GiB `azure-x64` VM even inside a ~126–131 GiB `quest-gate-*.scope`), while [`rattle/README.md:31`](/rattle/README.md#L31) promises 16 GiB workstation support.
  - Note that Bazel 9 requires `--local_resources=memory=<MB>` (the older `--local_ram_resources` flag was removed).
- **Consolidate one cgroup v2 memory-budget helper and preserve `--batch` for [`#61`](https://github.com/kixel-ai/rattle/issues/61):**
  - Provide a single checked-in shell helper (reconciling closed [PR `#62`](https://github.com/kixel-ai/rattle/pull/62)'s `rattle/bazel/local-ram-resources.sh` and merged [PR `#181`](https://github.com/kixel-ai/rattle/pull/181)'s `bazel_local_ram_mb()` in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh)) that walks `/proc/self/cgroup` and every finite ancestor cgroup v2 `memory.high` and `memory.max` file and computes `min(floor((min(memory.high, memory.max) - JVM_headroom) * 0.80), host_cap)` in MB, honoring [`rattle/bazel/proofs.bzl:54`](/rattle/bazel/proofs.bzl#L54) (`_RESERVED_PERCENT = 80`) without imposing a large minimum floor (removing PR `#181`'s `budget_mb < 8192` floor, which can overshoot tight cgroups).
  - Add `--batch` to the Bazel invocations in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh) (fixing PR `#181`'s regression where `scripts/rattle-proofs.sh` invokes `bazel query`, `bazel test`, and `bazel build` without `--batch`) so gated proof tasks never route heavy actions to a persistent Bazel server trapped in `t3code-*.scope`.
- **Wrap `bazel` in [`flake.nix`](/flake.nix#L47-L53) for ad-hoc `quest-gate-*.scope` runs:**
  - Replace the bare `ln -s bazelisk "$out/bin/bazel"` symlink in `common` ([`flake.nix:47-53`](/flake.nix#L47-L53), active across `nix develop`, `rattle-fhs`, and [`scripts/with-fhs`](/scripts/with-fhs)) with a thin wrapper that invokes `${lib.getExe pkgs.bazelisk}` directly (staying a transparent pass-through on macOS and outside `quest-gate-*.scope`) and reuses the single checked-in budget helper rather than duplicating cgroup math.
  - Activate injection **only** when `/proc/self/cgroup` places the process inside `quest-gate-*.scope`, `RATTLE_BAZEL_UNBOUNDED` is unset/empty, and the Bazel subcommand (parsed past startup options) is build-derived (`build`, `test`, `run`, or `coverage`):
    - Inject `--local_resources=memory=<budget_mb>` immediately **after** the subcommand and **before** user arguments so an explicit user `--local_resources=memory=...` wins cleanly.
    - Leave non-build subcommands (`info`, `query`, `clean`, `shutdown`, `version`, etc.) untouched.
    - **Never** inject a per-invocation temporary `--bazelrc` startup flag, which would force Bazel to restart its server on every command.
  - Guard against [`#61`](https://github.com/kixel-ai/rattle/issues/61) when ad-hoc build-derived `bazel` runs inside `quest-gate-*.scope`, preserving [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md)'s rejection of a `bazel shutdown` wrapper: never kill another agent's live server; instead avoid silently routing a gated build to a pre-existing persistent Bazel server living in `t3code-*.scope` (e.g., detect whether the target output base already has a live server in a tighter/non-gate scope and refuse loudly or isolate safely instead of running heavy actions inside the 16 GiB agent cgroup).
- **Audit and reserve memory for remaining unreserved wide-sweep actions:**
  - Beyond [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md)'s core reservations (`RattleObject`, `RattleBodies`, `RattleLink`, `AnttCheck`, `antt_elab`, `antt_refiner`, `antt_tactics`), measure peak RSS and add calibrated `resources:memory` execution requirements / test resource tags where concurrent wide sweeps materially add memory:
    - `RattleBuild` (`_build_whole`) and `RattleInterface` in [`rattle/bazel/rules.bzl:53-78`](/rattle/bazel/rules.bzl#L53-L78), [`rattle/bazel/rules.bzl:133`](/rattle/bazel/rules.bzl#L133), and [`rattle/bazel/rules.bzl:232-237`](/rattle/bazel/rules.bzl#L232-L237).
    - `_interpreter_test` ([`rattle/tests/defs.bzl:58-90`](/rattle/tests/defs.bzl#L58-L90)), `_errors_test` ([`rattle/tests/defs.bzl:199-227`](/rattle/tests/defs.bzl#L199-L227)), `logic_test` ([`rattle/bazel/logic.bzl:75-98`](/rattle/bazel/logic.bzl#L75-L98), covering `//tests/prover/*_test`), and any heavy targets under `rattle/examples/` and `rattle/tests/`.
  - Keep CPU and thread reservations coordinated with [`/quest/m1/fix-bazel-portability-threads-processor-and-notes.md`](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) so memory throttling and CPU scheduling do not starve or serialize unrelated targets unnecessarily.
- **Verification:**
  - Run the exact [`#178`](https://github.com/kixel-ai/rattle/issues/178) wide target set (`bazel test //tests/... //examples/... //library/... //logic/... //compiler/... //tools/...`) inside a ~126 GiB `quest-gate-*.scope` cap alongside concurrent sibling gates across cache hit/miss mixes; record peak RSS, swap/PSI, action concurrency, test completion, sibling survival, zero `systemd-oomd` kills, zero starvation/deadlock, and zero hidden test omission.
  - Run [`#61`](https://github.com/kixel-ai/rattle/issues/61)'s bidirectional cgroup-placement matrix (direct ungated `bazel info`/`query` followed by gated `bazel test` / `quest.toml` proof run, and the reverse order) verifying via `/proc/<pid>/cgroup` that gated JVM and `rattle` actions execute in `quest-gate-*.scope` and never silently run in `t3code-*.scope` or kill another agent's live server.
  - Verify wrapper edge cases: `RATTLE_BAZEL_UNBOUNDED=1` opt-out, explicit `--local_resources=memory=...` CLI override precedence, non-build subcommand pass-through (`info`, `query`, `clean`, `shutdown`), and `quest test --tier gate` (plus `bootstrap-static` because `flake.nix` changes).

## Required

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - lands `startup --max_idle_secs=300`, `quest.toml` `--batch`, and core `resources:memory` reservations for `RattleObject`/`RattleBodies`/`RattleLink`/`AnttCheck`/`antt_{elab,refiner,tactics}` so this quest builds on them without duplication

## Closes

- [#178](https://github.com/kixel-ai/rattle/issues/178)

## Related

- [Fix Bazel NixOS portability, prover thread scheduling, hosted processor forwarding, baseline --notes, and gate paths](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - coordinates CPU/thread reservations alongside action memory budgets
- [Share Bazel disk cache across worktrees and add guarded RATTLE_COMPILER_CACHE default](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) - downstream `#180` cache sharing layered onto the `flake.nix` `bazel` wrapper and cgroup bounds
- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - sibling `scripts/rattle-proofs.sh` merge-queue throughput quest
- [PR #181](https://github.com/kixel-ai/rattle/pull/181) - merged PR introducing `scripts/rattle-proofs.sh` (`bazel_local_ram_mb()`, currently missing `--batch` on `bazel query`/`test`/`build`)
- [PR #62](https://github.com/kixel-ai/rattle/pull/62) - earlier reviewed PR for `bound-build-memory.md` (closed as overlapped by PR `#181`), whose `rattle/bazel/local-ram-resources.sh` informs the consolidated budget helper
- [`kixel-ai/dotfiles#2068`](https://github.com/kixel-ai/dotfiles/issues/2068) - `azure-x64` `OomdKillBurst` incident lowering `quest-gate-*.scope` caps to ~126–131 GiB

## Hosts

- linux
- x86_64 - runs wide Bazel sweeps under cgroup v2 `quest-gate-*.scope` caps, `#61` cgroup-placement checks, and `rattle-proofs`
