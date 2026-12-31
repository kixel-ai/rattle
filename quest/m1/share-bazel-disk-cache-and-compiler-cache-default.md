# [S] Share Bazel disk cache across worktrees and add guarded RATTLE_COMPILER_CACHE default

## Goal

Share Bazel's action `--disk_cache` across worktrees with `mtime`-based, reader-safe bounded GC and unify a fail-closed, guarded `RATTLE_COMPILER_CACHE` default (active only when an existing user-owned, non-symlink, non-group/world-writable `${XDG_CACHE_HOME:-$HOME/.cache}/rattle-compiler-cache` directory is present, honoring explicit `RATTLE_COMPILER_CACHE=""` opt-out) with verified cross-worktree isolation and seed-migration safety.

Non-goals: overriding Bazel `9.3.1`'s already-shared default `--repository_cache` / `--repo_contents_cache` on single-user hosts, bounding ad-hoc `probe*.sh` / `exit 124` timeout runs (zero `probe*.sh` scripts exist in `kixel-ai/rattle`; belongs in `kixel-ai/quest` / agent discipline), exporting `RATTLE_COMPILER_CACHE` unconditionally in [`flake.nix`](/flake.nix) `shellHook` or auto-creating the compiler cache directory, weakening 5-stage `./bootstrap.sh` / `./bootstrap.sh <seed>` verification, or duplicating [`/quest/m2/fail-closed-bazel-and-compiler-stamps.md`](/quest/m2/fail-closed-bazel-and-compiler-stamps.md).

## Plan

Decided 2026-12-30 (maintainer, `/quest-import`): ✅ plan `[S]` quest `quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md` for [`#180`](https://github.com/kixel-ai/rattle/issues/180) with shared Bazel `--disk_cache` (`mtime`/reader-safe GC) and a guarded `RATTLE_COMPILER_CACHE` default only when an existing user-owned, non-symlink, non-group/world-writable `${XDG_CACHE_HOME:-$HOME/.cache}/rattle-compiler-cache` directory is present (honoring explicit `RATTLE_COMPILER_CACHE=""` opt-out and updating [`rattle/README.md:100`](/rattle/README.md#L100)), dropping `--repository_cache` churn on single-user hosts (Bazel `9.3.1` in [`rattle/.bazelversion`](/rattle/.bazelversion) already defaults `--repository_cache` and `--repo_contents_cache` under `<outputUserRoot>/cache/repos/v1`) and dropping out-of-scope `probe*.sh` (zero such scripts exist in the repository) (rejected: keeping `RATTLE_COMPILER_CACHE` strictly opt-in via env var; unconditional auto-creating default; folding into now-retired `fix-flake-cache-gates-and-dev-bootstrap.md`; closing on then-unreviewed [PR `#181`](https://github.com/kixel-ai/rattle/pull/181)).

- **Shared Bazel `--disk_cache` and reader-safe `mtime` GC (gated and ad-hoc `bazel`):**
  - Default the Bazel disk cache path to `${XDG_CACHE_HOME:-$HOME/.cache}/rattle-bazel-disk-cache` (overridable via `RATTLE_BAZEL_DISK_CACHE`, disabled via `RATTLE_BAZEL_DISK_CACHE=""` or explicit CLI `--disk_cache=`, and suppressed whenever `CI` or `GITHUB_ACTIONS` is non-empty so CI/queue jobs must pass an explicit path or `""`) from both [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh) (landed in [PR `#181`](https://github.com/kixel-ai/rattle/pull/181)) and the [`flake.nix`](/flake.nix) `bazel` wrapper added by [`/quest/m1/bound-adhoc-bazel-cgroup-resources.md`](/quest/m1/bound-adhoc-bazel-cgroup-resources.md).
  - Validate the cache directory fail-closed before enabling: non-symlink (`! -L`), owned by `$USER` (`-O`), and not group- or world-writable (`(mode & 0022) == 0`). Inject wrapper `--disk_cache=...` before user arguments so explicit `--disk_cache=` opt-outs in [`rattle/bootstrap/pack-checked.sh:18`](/rattle/bootstrap/pack-checked.sh#L18) and [`rattle/tests/programs/separate/study.sh:23`](/rattle/tests/programs/separate/study.sh#L23) continue to take precedence. Preserve CI trust isolation (`kx-queue` vs `kx-async`) via explicit env overrides.
  - Harden [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh)'s `prune_bazel_disk_cache` (which [PR `#181`](https://github.com/kixel-ai/rattle/pull/181) already switched to `%T@` `mtime` and `--experimental_disk_cache_gc_idle_delay=10s`):
    - Keep `--experimental_disk_cache_gc_max_size` alongside `--experimental_disk_cache_gc_idle_delay=10s` (strictly `< 300s` so idle GC finishes before [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md)'s `startup --max_idle_secs=300` server exit).
    - For `--batch` runs where Bazel idle GC never executes, preserve `mtime` (`%T@`) sorting (so `noatime` mounts like `/scratch` still reflect Bazel `DiskCacheClient` hits) and fix `prune_bazel_disk_cache` to evict `ac/` entries older than a live-reader grace window before unreferenced `cas/` blobs under a lock / atomic grace protocol (instead of deleting `cas/` and `ac/` files indiscriminately) so concurrent worktrees cannot hit `CacheNotFoundException`.
  - Do not override Bazel `9.3.1`'s already-shared default `--repository_cache` / `--repo_contents_cache` on single-user hosts (only wire explicit `--repository_cache` if CI runners use isolated ephemeral output user roots).
- **Guarded `RATTLE_COMPILER_CACHE` default (superseding [PR `#76`](https://github.com/kixel-ai/rattle/pull/76)'s env-only opt-in):**
  - Unify one fail-closed shell helper shared across [`rattle/bootstrap.sh`](/rattle/bootstrap.sh), [`rattle/bootstrap-dev.sh`](/rattle/bootstrap-dev.sh), and [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh) (NOT an unconditional export in [`flake.nix`](/flake.nix) `shellHook` that leaks into CI or untrusted environments):
    - Default `RATTLE_COMPILER_CACHE` to `${XDG_CACHE_HOME:-$HOME/.cache}/rattle-compiler-cache` **only when** `RATTLE_COMPILER_CACHE` is unset (`[ -z "${RATTLE_COMPILER_CACHE+x}" ]`, preserving explicit `RATTLE_COMPILER_CACHE=""` opt-out), neither `CI` nor `GITHUB_ACTIONS` is non-empty (`[ -z "${CI:-}" ] && [ -z "${GITHUB_ACTIONS:-}" ]`, defense-in-depth so CI/queue runners never activate an implicit host cache even if a job forgets to set the variable), **and** the directory already exists (`-d`, opt-in via directory creation — never auto-created), is not a symlink (`! -L`), is owned by `$USER` (`-O`), and is not group- or world-writable.
    - Keep CI and merge-queue workflows ([`.github/workflows/queue-build.yml`](/.github/workflows/queue-build.yml) and [`.github/workflows/nightly.yml`](/.github/workflows/nightly.yml)) setting `RATTLE_COMPILER_CACHE` explicitly rather than leaving it unset.
    - Preserve `./bootstrap.sh` and `./bootstrap.sh <seed>` always running a full 5-stage bootstrap without reading the cache (cache reuse stays strictly on explicit `--from-cache`, explicit `--reuse-image-cache` opt-in used only by `tier = gate` in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh), or non-bootstrap proof gate paths so unseeded, direct developer, and nightly `./bootstrap.sh` runs always build from source and pre-PR seed-migration and stage 4/5 equivalence checks are never bypassed).
  - Update [`rattle/README.md:100`](/rattle/README.md#L100) to document the guarded existing-directory default, its ownership/symlink/permission preconditions, and the `RATTLE_COMPILER_CACHE=""` opt-out.
- **Soundness and sequencing note:**
  - While `rattle/bazel/` compile and proof actions hash `compiler`, `logic.hashes`, and inputs under `--incompatible_strict_action_env`, [`rattle/BUILD.bazel:5-23`](/rattle/BUILD.bazel#L5-L23) (`//:bootstrapped` and `//:development`) does not verify `build/rattle` freshness until [`/quest/m2/fail-closed-bazel-and-compiler-stamps.md`](/quest/m2/fail-closed-bazel-and-compiler-stamps.md) (open [PR `#131`](https://github.com/kixel-ai/rattle/pull/131)) lands. Document this dependency clearly and coordinate with PR `#131` so ad-hoc `--disk_cache` builds are protected against stale `build/rattle` binaries, and keep one cache-default helper and one reader-safe `%T@` pruner in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh).
- **Verification matrix (per [`#180`](https://github.com/kixel-ai/rattle/issues/180) review):**
  - (a) **Cross-worktree reuse:** build/prove across two separate worktrees and confirm `--disk_cache` hits and guarded `RATTLE_COMPILER_CACHE` reuse.
  - (b) **Strict isolation:** run concurrent builds with different git revisions, compilers/seeds, `logic.hashes`, and Bazel flags (plus verify [`pack-checked.sh:18`](/rattle/bootstrap/pack-checked.sh#L18) and [`study.sh:23`](/rattle/tests/programs/separate/study.sh#L23) still bypass `--disk_cache`).
  - (c) **Fail-closed, CI/queue isolation & interrupted writes:** verify atomic temp-file publish, fail-closed rejection of symlink, wrong-owner, or group/world-writable cache dirs, non-creation of a missing compiler cache dir, explicit `RATTLE_COMPILER_CACHE=""` / `RATTLE_BAZEL_DISK_CACHE=""` opt-outs, and a queue/CI isolation check confirming that even when a valid mode-`0755` user-owned `${XDG_CACHE_HOME:-$HOME/.cache}/rattle-compiler-cache` (or `rattle-bazel-disk-cache`) exists, running with `RATTLE_COMPILER_CACHE=""` OR with `CI=true`/`GITHUB_ACTIONS=true` and the variable unset never reads from or publishes to the default directory (protecting `.github/workflows/queue-build.yml`'s candidate bootstrap).
  - (d) **Eviction under pressure:** trigger GC below the size cap while active concurrent readers run on a `noatime` mount / `mtime`-refreshed entries, confirming zero `CacheNotFoundException` failures and preservation of recently hit entries.
  - (e) **Offline reuse:** verify warm cache reuse with network access disabled.
  - (f) **Seed-migration safety:** confirm `./bootstrap.sh <seed>` still executes stage 1 through stage 5 even when a matching entry sits in `${XDG_CACHE_HOME:-$HOME/.cache}/rattle-compiler-cache`.
  - Run `quest test --tier gate` (plus `bootstrap-static` because `flake.nix` changes).

## Required

- [Bound ad-hoc and gated Bazel memory to cgroup v2 limits](/quest/m1/bound-adhoc-bazel-cgroup-resources.md) - establishes the `flake.nix` `bazel` wrapper and cgroup resource bounds prerequisite from `#178`
- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - establishes `#61` cgroup scope isolation, `--batch`, and `startup --max_idle_secs=300` prerequisite

## Closes

- [#180](https://github.com/kixel-ai/rattle/issues/180)

## Related

- [Enforce fresh compiler stamps, complete SOURCE_HASH, and non-skipping Bazel proof rules](/quest/m2/fail-closed-bazel-and-compiler-stamps.md) - open PR `#131` adding fail-closed `//:bootstrapped` freshness checks (`rattle/BUILD.bazel:5-23`) for ad-hoc `--disk_cache` builds
- [PR #181](https://github.com/kixel-ai/rattle/pull/181) - merged PR adding `scripts/rattle-proofs.sh` (`prune_bazel_disk_cache`, `--from-cache`, and `by-compiler` reuse); this quest layers reader-safe `ac/`-before-`cas/` pruning and guarded local defaults on top
- [PR #76](https://github.com/kixel-ai/rattle/pull/76) - introduced `RATTLE_COMPILER_CACHE` as strictly opt-in (now superseded by the maintainer's guarded existing-directory default decision)

## Hosts

- linux
- x86_64 - verifies cross-worktree Bazel `--disk_cache`, `mtime`/reader-safe GC, guarded `RATTLE_COMPILER_CACHE`, `rattle-proofs`, and seed-migration safety
