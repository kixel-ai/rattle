# [S] Fix antt/devloop.sh fail-open lane limit, pruning races, and cgroup/end-to-end verification

## Goal

Fix three live bugs in [`antt/devloop.sh`](/antt/devloop.sh) introduced by PR `#73` (which merged without running `devloop.sh` past `cargo fmt`) and verify the script end-to-end on a real host: fail closed to `DEVLOOP_MAX_LANES=1` on zero/unknown memory budgets, eliminate active-run deletion races in `prune_stale_lane_runs()`, guard `/proc/self/cgroup` under `set -euo pipefail`, account for `memory.high` and non-reclaimable cgroup memory (excluding clean page cache), drain lanes in deterministic completion/FIFO order, and run real end-to-end `--landing` and single-crate verification.

Non-goals: rewriting `antt/devloop.sh` for macOS/BSD Bash 3 (upstream already depends on GNU Bash 4+, `flock`, `pgrep`, and `sha256sum`), or changing Miri key hashing (owned by [`/quest/m1/unify-antt-miri-keys.md`](/quest/m1/unify-antt-miri-keys.md), open PR `#75`).

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ fix PR `#73`'s live fail-open, race, and crash bugs in `antt/devloop.sh` and execute the skipped end-to-end verification in a dedicated zero-bootstrap `[S]` `m1` quest (rejected: reverting PR `#73` wholesale, which would restore unbounded 38 GiB devloop concurrency and orphan worktree cache accumulation; leaving `devloop.sh` untested before `wire-assurance-gates-and-format-check.md` relies on it).

- **Fail closed when memory detection yields 0 or an exhausted cgroup ([`antt/devloop.sh:185-194`](/antt/devloop.sh#L185-L194)):**
  - Today `if (( DEVLOOP_MEMORY_BUDGET > 0 && ... ))` skips both branches when `DEVLOOP_MEMORY_BUDGET <= 0` (including when `remaining == 0` in a tight cgroup at line 149) and falls through to `DEVLOOP_MAX_LANES=4` (maximum concurrency right when RAM is exhausted!).
  - Change the guard so `DEVLOOP_MEMORY_BUDGET <= 32 GiB` (including `<= 0`) selects `DEVLOOP_MAX_LANES=1`.
- **Eliminate both active-run deletion races in `prune_stale_lane_runs()` ([`antt/devloop.sh:259-280`](/antt/devloop.sh#L259-L280)):**
  - **Lockless creation window (`L260->L261` vs `L269`):** Today a newly created `run.*` directory has no `.lock` yet when a concurrent `devloop.sh` scans `$ISOLATED/lanes/run.*`, causing `[[ -e "$run/.lock" ]]` to be false and immediately `rm -rf`ing the live run directory (and racing `.keep` at `L263`).
  - **Unlock-before-delete (`L275->L277`):** Today `eval "exec ${run_lock_fd}>&-"` releases the exclusive lock *before* `rm -rf -- "$run"`, and `L261-L262` never checks `(deleted)` on `DEVLOOP_RUN_LOCK_FD`.
  - Fix by staging the new directory under a non-`run.*` temp name (or holding `$ISOLATED/lanes/.prune.lock` exclusively around run creation/pruning), creating `.lock` + acquiring `flock --shared` (and `.keep` if set) *before* publishing as `run.*`, checking `(deleted)` on `DEVLOOP_RUN_LOCK_FD` (matching `open_devloop_lock()` at [`L74-L88`](/antt/devloop.sh#L74-L88)), keeping `run_lock_fd` open across `rm -rf -- "$run"`, and refusing to delete a lockless `run.*` unless it is past a safe staleness threshold.
- **Guard `/proc/self/cgroup` and tighten memory accounting ([`antt/devloop.sh:128-178`](/antt/devloop.sh#L128-L178)):**
  - Guard `</proc/self/cgroup` at [`L160`](/antt/devloop.sh#L160) with `if [[ -r /proc/self/cgroup ]]; then ... fi` so missing `/proc/self/cgroup` falls through cleanly to `/proc/meminfo` / `getconf _PHYS_PAGES` instead of aborting under `set -euo pipefail`.
  - Inspect `memory.high` alongside `memory.max` / `memory.limit_in_bytes` (matching PR `#62`'s `local-ram-resources.sh`) and subtract **non-reclaimable** cgroup memory instead of either `anon`-only or raw `memory.current`: compute `anon + shmem + unevictable + slab_unreclaimable` from cgroup v2 `memory.stat` (or `memory.current - inactive_file - active_file`, clamped `>= 0`; falling back to `memory.current` / `memory.usage_in_bytes` only when `memory.stat` is unavailable). Do **not** subtract raw `memory.current` directly, because Cargo builds fill clean reclaimable page cache up to the cgroup cap (PR `#73` `9c91a92b8` intentionally avoided raw `memory.current` so warm runs in a 64 GiB scope do not collapse to 1 lane). Remove the dead `DEVLOOP_MEMORY_LIMITED` variable (`L177`).
- **Deterministic lane draining & `CARGO_BUILD_JOBS` scoping ([`antt/devloop.sh:200-204,283-288,326-333`](/antt/devloop.sh#L283-L288)):**
  - Replace arbitrary Bash associative-array iteration (`for existing in "${!LANE_PID[@]}"; do join "$existing"; break; done`) with an explicit FIFO launch queue (or `wait -n` draining any finished lane first), preserving log ordering and avoiding stalling a free slot behind the slowest lane.
  - Cap per-lane `CARGO_BUILD_JOBS` when `CARGO_BUILD_JOBS` is unset on high-core boxes (so `DEVLOOP_MAX_LANES=4` does not spawn `4 * nproc` `rustc` workers), without lowering `CARGO_BUILD_JOBS` for sequential foreground steps after all background lanes have joined; scale default `DEVLOOP_TEST_POOL` down under tight `DEVLOOP_MEMORY_BUDGET`.
- **Verification (must actually execute end-to-end!):**
  - Run `bash -n antt/devloop.sh`, `shellcheck` (if available), and targeted shell unit tests covering `DEVLOOP_MEMORY_BUDGET=0 -> DEVLOOP_MAX_LANES=1`, concurrent `prune_stale_lane_runs()` under racing invocations (zero live deletions), and missing `/proc/self/cgroup` fallback.
  - Run `FMT_CHECK=1 ./devloop.sh --landing` and `./devloop.sh antt-appendvec` end-to-end on a host with `cargo fmt` (pinned nightly toolchain), recording actual peak cgroup RSS and post-run `$ISOLATED` disk footprint in `## Validation`.

## Related

- [Unify Miri cache-key hashing across antt/devloop.sh and miri.sh](/quest/m1/unify-antt-miri-keys.md) - open PR `#75` edits `antt/devloop.sh:621-652` (non-overlapping with `L45-L370`)
- [Wire recursion-audit, stack_test, and rattle_format --check](/quest/m2/wire-assurance-gates-and-format-check.md) - builds on bounded `antt/devloop.sh`

## Hosts

- linux
- x86_64 - runs end-to-end `antt/devloop.sh` with pinned nightly `cargo fmt` and measures cgroup peak RSS / disk footprint
