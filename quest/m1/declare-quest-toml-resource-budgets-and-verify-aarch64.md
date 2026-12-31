# [S] Declare quest.toml resource budgets and verify aarch64-linux checks

## Goal

Measure and declare calibrated `cpus` and `memory` budgets for every heavy task in [`quest.toml`](/quest.toml) (enabling `[gate] require_memory = true` so `quest check` fails closed on unbudgeted `main`-phase tasks while remaining admittable on 60 GiB workstations and stopping admission floods on 512 GiB `azure-x64`), and empirically verify `antt-recursion-audit`, `antt-tests`, `bootstrap-static`, and `reference-check` on `aarch64-linux` (`azure-arm`).

Non-goals: changing Bazel's internal `--local_resources=memory=<MB>` or cgroup v2 wrapper (owned by [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md) and [`/quest/m1/bound-adhoc-bazel-cgroup-resources.md`](/quest/m1/bound-adhoc-bazel-cgroup-resources.md)), running `x86_64`-only `[tests.rattle-proofs]` on `aarch64-linux`, offloading quests whose paths trigger `[tests.rattle-proofs]` (`antt/crates/**`, `antt/kernels/**`, `antt/lib/**`, `antt/port/**`, `rattle/reference/**`) away from `x86_64`, or expanding `[tests.antt-tests]` to `antt/devloop.sh --landing` (owned by [`/quest/m1/close-quest-toml-gates-and-kernel-assertions.md`](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md)).

## Plan

Decided 2026-12-30 (orchestrator, `/quest-import`): ✅ plan standalone `[S]` `m1` quest `quest/m1/declare-quest-toml-resource-budgets-and-verify-aarch64.md` for [`#194`](https://github.com/kixel-ai/rattle/issues/194) so `quest.toml` `cpus`/`memory` budgets are grounded in cgroup measurements across both 512 GiB `azure-x64` and 60 GiB workstations and non-`x86_64` checks are empirically verified on `aarch64-linux` without blocking on dense sibling `m1` quests (rejected: fixing directly without measurements; folding into `/quest/m1/bound-build-memory.md` or [PR `#192`](https://github.com/kixel-ai/rattle/pull/192); splitting into two `[XS]` quests).

- **Measure and declare calibrated `cpus`/`memory` budgets and `[gate] require_memory = true` ([`quest.toml`](/quest.toml)):**
  - Today none of the six tasks in [`quest.toml`](/quest.toml) — `quest-check` ([`L12-17`](/quest.toml#L12-L17)), `antt-recursion-audit` ([`L19-40`](/quest.toml#L19-L40)), `antt-tests` ([`L42-82`](/quest.toml#L42-L82)), `bootstrap-static` ([`L84-106`](/quest.toml#L84-L106)), `reference-check` ([`L108-163`](/quest.toml#L108-L163)), and `rattle-proofs` ([`L165-213`](/quest.toml#L165-L213)) — declare `cpus` or `memory`, and `[gate]` is absent. As a result, `quest gate` / `quest admit` budgets the 4 CPU / 4 GiB default while live `rattle-proofs` runs consume 12–44 cores and 40–83 GiB (peaking at 221.7 GiB) and the other four Linux tasks spawn 6–8 Cargo jobs (`scripts/build-jobs.sh 6` / `8`).
  - Measure repeated cgroup `memory.peak` and CPU usage across all heavy tasks (`antt-recursion-audit`, `antt-tests`, `bootstrap-static`, `reference-check`, and `rattle-proofs` in both `tier = pr` and `tier = gate`), and ground every declared `cpus` (integer) and `memory` (size string, e.g. `"40G"`) value on `[tests.<name>]` in those measurements.
  - Because [PR `#192`](https://github.com/kixel-ai/rattle/pull/192) moves `[tests.bootstrap-static]` out of `phase = "fast"` to `phase = "main"`, `bootstrap-static` must declare `cpus` and `memory` alongside `rattle-proofs` and the other Cargo/AnTT tasks.
  - Add `[gate] require_memory = true` so `quest check` fails closed if any `phase = "main"` task omits `memory`.
  - **Check the 60 GiB workstation admission constraint:** explicitly verify how `quest gate` handles declared `memory` on 60 GiB hosts (`desktop` / `fedora`, where `rattle-proofs` cgroup-caps Bazel to ~19–27 GiB) versus 512 GiB `azure-x64`, ensuring the declared `memory` budget stops `azure-x64` admission floods without deadlocking or refusing admission on 60 GiB workstations.
- **Empirically verify `aarch64-linux` (`azure-arm`) non-`x86_64` checks:**
  - `quest test --json --all --os linux --arch aarch64` already selects all five non-`rattle-proofs` tasks (`quest-check`, `antt-recursion-audit`, `antt-tests`, `bootstrap-static`, `reference-check`) because only `[tests.rattle-proofs]` sets `arch = ["x86_64"]` ([`quest.toml:168`](/quest.toml#L168)).
  - Static inspection shows no obvious `x86_64`-only blockers in [`flake.nix:19-40`](/flake.nix#L19-L40), [`flake.nix:68-127`](/flake.nix#L68-L127) (`packages.aarch64-linux.fhs`), [`scripts/with-fhs`](/scripts/with-fhs), [`rattle/bootstrap/build-static.sh:25-30`](/rattle/bootstrap/build-static.sh#L25-L30) (`unset RUSTC_WRAPPER` + native `rustc --print host-tuple`), [`rattle/bootstrap/check-static.sh:14-27`](/rattle/bootstrap/check-static.sh#L14-L27), [`rattle/bootstrap/image/allocator.rs:118-120`](/rattle/bootstrap/image/allocator.rs#L118-L120), [`rattle/bootstrap/mounts/generate.sh:12`](/rattle/bootstrap/mounts/generate.sh#L12), [`rattle/bootstrap/check-steps.sh:9`](/rattle/bootstrap/check-steps.sh#L9), or [`antt/kernels/judge/src/raw.rs:547-553`](/antt/kernels/judge/src/raw.rs#L547-L553), but none of those four heavy tasks have been empirically verified on `aarch64-linux`.
  - Run `quest test --all --only <task>` for `antt-recursion-audit`, `antt-tests`, `bootstrap-static`, and `reference-check` on real `aarch64-linux` (`azure-arm`) inside [`scripts/with-fhs`](/scripts/with-fhs), fixing any toolchain, demangler, allocator, or linker issue uncovered.
- **Audit quest `## Hosts` and document the downstream `aarch64-linux` test trap:**
  - Audit `## Hosts` across quests whose touched files do not trigger `[tests.rattle-proofs].paths` and whose required verification does not run `antt/devloop.sh --landing`, removing unnecessary `x86_64` pins while keeping `x86_64` on every quest whose paths match `rattle-proofs.paths` (`antt/crates/**`, `antt/kernels/**`, `antt/lib/**`, `antt/port/**`, `rattle/reference/**`, etc.) or whose verification runs `antt/devloop.sh --landing` (for example, [`/quest/m1/fix-antt-devloop-fail-open-and-races.md`](/quest/m1/fix-antt-devloop-fail-open-and-races.md) must keep `x86_64` because `devloop.sh --landing` executes the `x86_64`-calibrated stack/depth tests below, neither of which is in `LANDING_SKIP` at [`antt/devloop.sh:36-38`](/antt/devloop.sh#L36-L38)).
  - Flag the downstream `aarch64-linux` trap for [`/quest/m1/close-quest-toml-gates-and-kernel-assertions.md`](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md): [`antt/crates/antt/tests/a_long_list_is_admitted.rs:8`](/antt/crates/antt/tests/a_long_list_is_admitted.rs#L8) and [`antt/crates/antt/tests/nesting_floor_tool.rs:9`](/antt/crates/antt/tests/nesting_floor_tool.rs#L9) are `#![cfg(target_os = "linux")]` with `x86_64`-calibrated stack/depth constants and will run on `aarch64-linux` once `[tests.antt-tests]` expands to `antt/devloop.sh --landing`.
- **Verification:**
  - Run `quest check` (confirming `[gate] require_memory = true` fails closed when a `main`-phase task omits `memory` and passes with the calibrated budgets declared).
  - Record repeated cgroup `memory.peak` and CPU measurements for `antt-recursion-audit`, `antt-tests`, `bootstrap-static`, `reference-check`, and `rattle-proofs` (`pr` and `gate` tiers), plus `quest gate` admission verification on both 512 GiB `azure-x64` and a 60 GiB workstation (`desktop` / `fedora`).
  - Run remote verification on `aarch64-linux` (`azure-arm`) (`quest test --all --only <task>` for `antt-recursion-audit`, `antt-tests`, `bootstrap-static`, and `reference-check`) and on macOS (`bootstrap-static`), recording all passing results.

## Closes

- [#194](https://github.com/kixel-ai/rattle/issues/194)

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - owns Bazel, Cargo, and bootstrap internal memory guardrails
- [Bound ad-hoc and gated Bazel memory to cgroup v2 limits](/quest/m1/bound-adhoc-bazel-cgroup-resources.md) - owns the `flake.nix` Bazel cgroup v2 wrapper and wide-sweep action reservations
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - expands `[tests.antt-tests]` to `devloop.sh --landing` (exposing `a_long_list_is_admitted.rs` and `nesting_floor_tool.rs` on `aarch64-linux`)
- [Fix Bazel NixOS portability, prover thread scheduling, hosted processor forwarding, baseline --notes, and gate paths](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - coordinates `quest.toml` path triggers and Bazel thread scheduling
- [Fix antt/devloop.sh fail-open lane limit, pruning races, and cgroup/end-to-end verification](/quest/m1/fix-antt-devloop-fail-open-and-races.md) - must keep `x86_64` in `## Hosts` because its required `devloop.sh --landing` verification runs the `x86_64`-calibrated stack/depth tests
- [PR #192](https://github.com/kixel-ai/rattle/pull/192) - moves `[tests.bootstrap-static]` out of `phase = "fast"` to `phase = "main"`

## Hosts

- linux
- x86_64 - measures `rattle-proofs` (`pr`/`gate`) cgroup peak RSS and CPU and verifies `azure-x64` vs 60 GiB workstation admission (`aarch64-linux` and macOS checks are remote verification steps in `## Plan`)
