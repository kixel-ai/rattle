# [S] Parallelize LTO bootstrap image build and harden bootstrap wait loops

## Goal

Cut 5-stage seeded `./bootstrap.sh` wall time by ~20% on multi-core `x86_64-linux` hosts without changing the produced binary bytes, by building the fat-LTO/PGO AnTT `image` in the background alongside Stages 2–4 while Stages 2–3 link a fast non-LTO `quick_image` (Stages 4 and 5 still link the full LTO/PGO `image` and verify byte-identical `stage4 == stage5`), and harden `rattle/bootstrap/steps.sh` against bash `wait` PID-reuse masking failed background jobs.

Non-goals: weakening or skipping the 5-stage `stage4 == stage5` byte-identity check, changing `tier = pr` `rattle-dev` builds, reading cached images during unseeded `./bootstrap.sh` or `tier = nightly`, or duplicating the PGO `image` cache and seed-deadlock work in [`/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md`](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md).

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2): ✅ isolate the `rattle/bootstrap.sh` / `rattle/bootstrap/steps.sh` parallel LTO `image` optimization (`disturbing/rattled#89`, Apache-2.0) and bash `wait` PID-reuse fix (`guizo-lang/guizo` `eb5f058e`, Apache-2.0) into a standalone `[S]` `m1` quest so it does not force 5-stage bootstrap migrations onto unrelated compiler speedups or conflict unnecessarily with PR `#201`.

- **Parallel LTO `image` during 5-stage bootstrap ([`rattle/bootstrap.sh`](/rattle/bootstrap.sh), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh)):**
  - Port `disturbing/rattled#89` (Apache-2.0): when a 5-stage bootstrap must build the LTO/PGO `image` from source (unseeded, direct developer `./bootstrap.sh <seed>`, `nightly`, or `gate` cache miss), launch `build_image` in the background as soon as Stage 2's `compile_with_prover` finishes (it needs the `build/stage2/{antt.shims,rattle.imports}` written there), so it overlaps the Stage 2 link, Stage 3 and the Stage 4 compile, while Stages 2–3 link against a fast non-LTO `quick_image` (keeping `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true`).
  - Join the background `build_image` process before linking Stage 4 so Stages 4 and 5 link the exact same fat-LTO/PGO `image` and produce a byte-identical `stage4 == stage5` binary (verified in `disturbing/rattled#89` at `33m48s → 26m24s` on 16 cores with identical SHA-256).
  - **Clean teardown on Stage 2/3 failure:** install an `EXIT`/`INT`/`TERM` trap in `rattle/bootstrap.sh` (or `steps.sh`) that terminates and reaps the background `build_image` process group if Stage 2 or Stage 3 fails under `set -e`, preventing orphaned Cargo builds from contending for `build/cargo/profiled` on subsequent runs.
  - **Forward `CARGO_BUILD_JOBS` explicitly through `env -i`:** because `cargo_in_workspace` in `rattle/bootstrap/steps.sh` runs under `env -i` and currently passes only `IMAGE_PROFILE`, forward `CARGO_BUILD_JOBS` (computed via `scripts/build-jobs.sh` and cgroup memory checks) explicitly into both `build_image` and `quick_image` (do not rely on ambient exports), and fall back to serial `build_image` when effective cgroup/host RAM is `< 48 GiB` so 27 GiB workstation scopes stay OOM-free.
  - Coordinate cleanly with [`/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md`](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md): if `--reuse-image-cache` hits on a `gate` run, skip background `build_image` and `quick_image` entirely.
- **Bash `wait` PID-reuse audit ([`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh)):**
  - Inspect and port `guizo-lang/guizo` `eb5f058e` (`failed-job-passes-wait.md`, Apache-2.0): ensure every background job pool in `steps.sh` records and reaps exit statuses without relying on a stale PID after a child exits (preventing Linux PID reuse from masking a failed compile/link job).
- **Provenance & verification:**
  - Record full Apache-2.0 provenance (source repo, PR/commit SHA, original author, local changes) in commit messages.
  - Because this touches `rattle/bootstrap.sh` and `rattle/bootstrap/steps.sh`, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` on `x86_64-linux` confirming byte-identical `stage4 == stage5`, compare SHA-256 against the pre-change build on the same commit, and capture before/after wall-clock and peak cgroup RSS.
  - Add unit/shell tests covering both (a) failed background job propagation in `steps.sh` and (b) early Stage 2/3 failure terminating and reaping the background `build_image` process with zero orphan processes left running, and run `quest test --tier gate`.

## Related

- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - sibling `m1` bootstrap/gate PR (`#201`) touching `rattle/bootstrap.sh` and `rattle/bootstrap/steps.sh`
- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - coordinates tight-cgroup RAM ceilings during parallel bootstrap
- [Fix bootstrap/cache races, fail-open image-hash checks, nightly shallow clone, and macOS export portability](/quest/m1/harden-bootstrap-cache-races-and-nightly.md) - sibling `m1` quest also editing `rattle/bootstrap.sh` and `steps.sh`; it owns cache locking and the `bootstrap-dev.sh` job traps

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage `./bootstrap.sh <seed>` (`stage4 == stage5`), SHA-256 identity check, and tight-cgroup memory verification
