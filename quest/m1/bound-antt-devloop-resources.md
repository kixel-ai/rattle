# [S] Bound antt/devloop.sh lane concurrency, memory, and worktree cache growth

## Goal

Prevent [`antt/devloop.sh`](/antt/devloop.sh) from spiking to ~38 GiB RAM and leaking ~25+ GiB of uncleaned `~/.cache/antt-devloop/<sha256>` build directories per ephemeral agent worktree, unlocking concurrent AnTT development on both `aarch64-linux` (`azure-arm`) and `x86_64-linux` hosts without weakening any `devloop.sh` gate check.

Non-goals: removing any check, audit build, or test from `antt/devloop.sh`, altering `antt/Cargo.toml` safety invariants (`overflow-checks = true`, `antt-appendvec` debug assertions), or modifying `rattle/` compiler or Bazel builds (no `rattle/build/rattle` bootstrap required).

## Plan

- **Bound lane concurrency and Cargo parallelism ([`antt/devloop.sh`](/antt/devloop.sh#L105-L130), [`antt/devloop.sh`](/antt/devloop.sh#L340-L358)):**
  - Add `DEVLOOP_MAX_LANES` (auto-sized from cgroup `memory.max` / available RAM, e.g. 1 lane under ≤32 GiB budgets, 2 lanes under ≤64 GiB, full 4 lanes when headroom allows, with explicit env override) and respect `CARGO_BUILD_JOBS` across lanes so concurrent agents running `devloop.sh` do not stack 38 GiB peak-RAM runs.
- **Reclaim per-lane target directories on join ([`antt/devloop.sh`](/antt/devloop.sh#L117-L135)):**
  - Remove `$ISOLATED/lanes/$LANE` immediately after `join` completes (unless `DEVLOOP_KEEP_LANES=1` is set) so one-shot audit/clippy/release lanes do not retain tens of GiB of stale `target/` trees on disk per worktree.
- **Prune orphaned `~/.cache/antt-devloop/<hash>` directories ([`antt/devloop.sh`](/antt/devloop.sh#L50-L65)):**
  - Write the canonical checkout path into `$ISOLATED/.workspace-path` on each run, take a shared lock on `$ISOLATED/.lock` while running, and on startup prune sibling directories under `${XDG_CACHE_HOME:-${HOME}/.cache}/antt-devloop/` whose recorded `.workspace-path` no longer exists (taking a non-blocking exclusive `flock` before removal so live runs are never touched).
  - Document `DEVLOOP_TARGET_DIR` (e.g. pointing under a worktree's `.tmp/` so worktree removal reclaims all disk automatically).
- **Verification:**
  - Run `FMT_CHECK=1 ./devloop.sh --landing` and a single-crate run (`./devloop.sh antt-appendvec`) on Linux (`aarch64` or `x86_64`), confirming all gate checks pass with zero behavioral regressions.
  - Report before/after peak RSS and post-run `$ISOLATED` disk footprint, and test orphan cache pruning against a synthetic deleted-worktree marker while confirming an actively locked sibling cache directory is skipped.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - sibling build-system memory guardrails for `rattle/`
- [Unify Miri cache-key hashing across antt/devloop.sh and miri.sh](/quest/m1/unify-antt-miri-keys.md) - sibling quest touching `antt/devloop.sh`

## Hosts

- linux - runs natively on both `aarch64` and `x86_64` without requiring a `rattle` bootstrap
