# [S] Fix bootstrap/cache races, fail-open image-hash checks, nightly shallow clone, and macOS export portability

## Goal

Eliminate live concurrency races, fail-open stamp checks, CI seed/cache bugs, and macOS portability breaks across `scripts/rattle-proofs.sh`, `rattle/bootstrap*.sh`, `rattle/bootstrap/`, and `.github/workflows/nightly.yml`—without changing compiler, logic, or stdlib semantics.

Non-goals: duplicating [`/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md`](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) (PR `#201`'s 1-stage O3 gate and `touched_bootstrap=1` seed fallback), PR `#202` (`isolate-unlanded-compiler-cache-seeds` for `#200`), [`/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md`](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) (`bazel_disk_cache` GC and default `RATTLE_COMPILER_CACHE`), or [`/quest/m1/fix-antt-devloop-fail-open-and-races.md`](/quest/m1/fix-antt-devloop-fail-open-and-races.md) (`antt/devloop.sh`).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-plan` repo-wide bug hunt): ✅ bundle the zero-compiler-change bootstrap/cache/nightly/recheck script bugs into a focused `[S]` `m1` quest so multi-worktree runs, `nightly.yml`, `recheck.sh`, and `aarch64-darwin` `export-compiler-mir.sh` fail closed and stop racing (rejected: leaving fail-open stamp checks and destructive cache TOCTOU races until they corrupt a merge-queue run; folding script fixes into PR `#201` and delaying merge-queue O3 speedups).

- **Fail-closed local reuse & verify-before-install ([`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh#L104-L120), [`scripts/rattle-proofs.sh:355-363,416-433,471-472`](/scripts/rattle-proofs.sh#L355-L363), [`rattle/bootstrap.sh:78-94,146-158`](/rattle/bootstrap.sh#L78-L94)):**
  - Make `can_reuse_local_rattle()` fail closed unconditionally whenever `rattle/build/rattle.image-hash` is absent (`[[ -x rattle/build/rattle && -f rattle/build/rattle.image-hash ]] || return 1`), matching `can_reuse_local_rattle_dev()`, and set `touched_image_files=1` for `rattle/compiler/backend/abi/tables/{assembly,listings}/*` (which `hash_image()` hashes at [`rattle/bootstrap/steps.sh:424`](/rattle/bootstrap/steps.sh#L424)).
  - Run `check_rattle_stamps` on candidate binaries (`$cache_src` or `build/stage5/rattle`) **before** calling `install_atomic` into `rattle/build/rattle` and **before** `publish_compiler_cache`, so a failed stamp check never leaves a rejected compiler in `build/rattle`.
  - Move `resolve_by_compiler_entry()` into [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh) and call it from both `rattle/bootstrap.sh --from-cache` and `scripts/rattle-proofs.sh` so `--from-cache` honors `by-compiler/<key>.key` and preserves Bazel remote cache hits.
- **`.github/workflows/nightly.yml` shallow clone & shared-cache isolation ([`.github/workflows/nightly.yml:41-43,64-66,71-72,90-91,100-101`](/.github/workflows/nightly.yml#L41-L43)):**
  - Set `fetch-depth: 64` (matching `find_verified_seed_in_cache`'s `-n 64` walk) on `actions/checkout` so `git rev-parse HEAD^` and `by-commit/<parent_sha>.key` ancestor resolution actually execute instead of silently falling back to `latest-seed.key`.
  - Keep the separate `cache` and `full` concurrency groups (merging them would let a second `push` cancel a pending scheduled `full` nightly run under GitHub's single-pending-run queue limit, silently dropping daily `//compiler:runs` coverage). Instead, isolate per-mode dev caches (`RATTLE_DEV_CACHE="$HOME/.cache/rattle-async-dev-${mode}"`, `RATTLE_DEV_CARGO_TARGET_DIR="$HOME/.cache/rattle-async-cargo-${mode}"`) and serialize writes to the shared writable `RATTLE_COMPILER_CACHE` via `flock` (using a lockfile beside the cache root) so concurrent `push` and `schedule`/`workflow_dispatch` runs cannot race on cache files.
- **Multi-worktree cache, locking & trap races ([`rattle/bootstrap-dev.sh:40-43,101-112,147-156`](/rattle/bootstrap-dev.sh#L101-L112), [`rattle/bootstrap/steps.sh:118-126,174,407-414,467-468`](/rattle/bootstrap/steps.sh#L118-L126), [`scripts/rattle-proofs.sh:300-324`](/scripts/rattle-proofs.sh#L300-L324), [`rattle/bootstrap.sh:53,85,91,149`](/rattle/bootstrap.sh#L53)):**
  - Fix destructive publish TOCTOU in `store_dev_entry`, `store_cached_file`, and `publish_compiler_cache`: never `rm -rf "$entry"` if `$entry` was absent before verification; move verified-corrupt entries aside via `mv` to a unique sibling name before deleting so a concurrent publisher's valid entry is never wiped.
  - Touch hit entries' `mtime` in `bootstrap-dev.sh` / `build_antt_dev` and add a reader-safe minimum `mtime` grace window (e.g., 15 minutes) in `prune_dev_cache()` so hot `core`/`std`/`antt-dev` entries are evicted LRU rather than FIFO and never deleted mid-copy.
  - Make `hash_logic()` write its generated call table inside a `mktemp -d` directory instead of mutating shared `build/call-table` in place; acquire `build/quest-logic-hashes.lock` and use `mktemp` for `.image-hash` / `cache-logic-hashes` in `bootstrap.sh`.
  - In `bootstrap-dev.sh`, close inherited `flock` FD 9 (`9>&-`) inside background `obj_pids` subshells and terminate/reap `obj_pids` in the `EXIT` trap before `rm -rf "$work"`.
- **Portability & helper script fixes ([`rattle/bootstrap/export-compiler-mir.sh:11,14,38,40`](/rattle/bootstrap/export-compiler-mir.sh#L11-L40), [`rattle/bootstrap/steps.sh:174`](/rattle/bootstrap/steps.sh#L174), [`rattle/bootstrap/recheck/caches.sh:19`](/rattle/bootstrap/recheck/caches.sh#L19), [`rattle/bootstrap/recheck/recheck.sh:27,97`](/rattle/bootstrap/recheck/recheck.sh#L27), [`rattle/bootstrap/mounts/generate.sh:42-52`](/rattle/bootstrap/mounts/generate.sh#L42-L52)):**
  - Fix `export-compiler-mir.sh` on `aarch64-darwin` and nonexistent parent dirs: guard `shopt -s inherit_errexit` for Bash 3.2 (matching `build-static.sh:12`), port `absolute_path()` for nonexistent outputs, and replace GNU-only `sha256sum` / `mv --no-target-directory` with portable equivalents.
  - Run `(cd ../antt && rustc -vV)` in `hash_antt_dev_inputs()` (`steps.sh:174`) so non-Nix `rustup` hosts hash `antt/rust-toolchain.toml`'s toolchain instead of the default toolchain.
  - Fix `recheck/caches.sh:19` so non-compiler programs don't fail silently under `set -e` and logic caches emit in topological order (`checked_linux_logic`, `front_logic`, `backend_logic`, `logic`); sanitize `RUSTFLAGS` / clean up `$own` in `recheck.sh`.
  - Scope constant evaluation inside an associative array (or small Python/awk helper) in `bootstrap/mounts/generate.sh` instead of `printf -v "$name"`, handling uppercase hex (`0xDEAD_BEEF`), global `/g` replacement, and `pub(crate) const`.
- **Verification:**
  - Add targeted shell regression tests exercising: missing `rattle.image-hash` refusal, verify-before-install preserving existing `build/rattle` on corrupt cache entry, `resolve_by_compiler_entry` in `--from-cache`, concurrent `store_cached_file` without deleting valid entries, `recheck/caches.sh` on both non-compiler and compiler targets, `mounts/generate.sh` with uppercase hex / `pub(crate)` / reserved shell names, and `export-compiler-mir.sh` dry-run/path handling on macOS and Linux.
  - Run `quest test --tier pr` on Linux and verify `export-compiler-mir.sh` + `bootstrap-static` on `aarch64-darwin`.

## Related

- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - sibling `m1` `scripts/rattle-proofs.sh` / `steps.sh` quest (PR `#201`)
- [Share Bazel disk cache across worktrees and add guarded RATTLE_COMPILER_CACHE default](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) - sibling `m1` cache sharing quest
- [Close Bazel overflow-checks, lemmas_test, tool, and image-test verification gaps](/quest/m1/close-bazel-overflow-lemmas-and-tool-gates.md) - companion `m1` build/gate audit quest

## Hosts

- linux
- x86_64 - tests `rattle-proofs.sh`, `bootstrap*.sh`, `recheck/caches.sh`, and `mounts/generate.sh`
- macos - verifies `export-compiler-mir.sh` and `bootstrap-static` on Bash 3.2 / BSD tools
