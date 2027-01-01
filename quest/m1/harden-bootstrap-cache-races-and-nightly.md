# [M] Harden bootstrap/cache races, isolate unlanded seeds, fix nightly shallow clone, and fix macOS export

## Goal

Eliminate live concurrency races, fail-open stamp checks, unlanded-branch seed poisoning (`#200`), CI shallow-clone/cache bugs, and macOS portability breaks across `scripts/rattle-proofs.sh`, `rattle/bootstrap*.sh`, `rattle/bootstrap/`, and `.github/workflows/nightly.yml`—without changing compiler, logic, or stdlib semantics—in one consolidated seeded-bootstrap PR.

Non-goals: duplicating [`/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md`](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) (PR `#201`'s 1-stage O3 gate and `touched_bootstrap=1` seed fallback), [`/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md`](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) (`bazel_disk_cache` GC and default `RATTLE_COMPILER_CACHE`), or [`/quest/m1/fix-antt-devloop-fail-open-and-races.md`](/quest/m1/fix-antt-devloop-fail-open-and-races.md) (`antt/devloop.sh`).

## Plan

Decided 2026-12-31 (orchestrator, `/quest-plan` repo-wide bug hunt) and consolidated 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ merge `isolate-unlanded-compiler-cache-seeds.md` (`#200`) into this quest so `rattle/bootstrap/steps.sh`, `rattle/bootstrap*.sh`, `scripts/rattle-proofs.sh`, and `.github/workflows/nightly.yml` (`fetch-depth: 64`) land in a single seeded 5-stage bootstrap with zero cross-PR file collisions (rejected: landing two overlapping `steps.sh` + `nightly.yml` PRs and paying two 5-stage bootstraps).

- **1. Isolate unlanded branches from shared `RATTLE_COMPILER_CACHE` fallback seeds ([`#200`](https://github.com/kixel-ai/rattle/issues/200), [`rattle/bootstrap/steps.sh:383-491`](/rattle/bootstrap/steps.sh#L383-L491), [`rattle/bootstrap-dev.sh:24-31`](/rattle/bootstrap-dev.sh#L24-L31)):**
  - Add a fail-closed `is_clean_worktree()` helper checking `git rev-parse --is-inside-work-tree`, `git diff --quiet HEAD --`, `git diff --cached --quiet HEAD --`, AND empty `git -C "$(git rev-parse --show-toplevel)" ls-files --others --exclude-standard` (running from repo root so untracked files under `antt/crates/` or `x86-model/` are never missed when callers run after `cd rattle`). Use `is_clean_worktree()` for **both** `by-commit/$head_sha.key` and `latest-main-seed.key` writes.
  - Migrate the shared fallback pointer from legacy `latest-seed.key` to `$cache_root/latest-main-seed.key` and ignore legacy `latest-seed.key` on read. Gate `latest-main-seed.key` updates in `record_compiler_cache_commit()` on all of: (a) `is_clean_worktree`, (b) `HEAD` is an ancestor of `origin/main` (falling back to local `main` only when `origin/main` is absent), and (c) monotonicity (store `<full_key>` on line 1 and `<head_sha>` on line 2 atomically via `mv -T`; refuse to move backwards if `<prev_sha>` exists in git and is not an ancestor of `HEAD`). Keep unlanded branches publishing `$cache_root/$full_key`, `by-compiler/$compiler_only_key`, `antt-dev/$antt_key`, and (when clean) `by-commit/$head_sha.key`.
  - In `find_verified_seed_in_cache(..., require_commit=0)`, keep exact `by-commit/$commit_sha.key` and compiler-equivalent ancestor lookup first; on miss, (a) walk first-parent ancestors of `origin/main` (or `main`, bounded `-n 64`) for the nearest verified `by-commit/<anc>.key`, (b) try `latest-main-seed.key` (line 1), and (c) **delete the unfiltered top-level mtime directory scan** (`steps.sh:424-433`), failing closed if neither lookup succeeds.
  - Pass `head_sha=$(git rev-parse HEAD 2>/dev/null || true)` into `find_verified_seed_in_cache` in [`rattle/bootstrap-dev.sh:26`](/rattle/bootstrap-dev.sh#L26) and document `main`-only fallback seeds in [`rattle/README.md:98-100`](/rattle/README.md#L98-L100).
- **2. Fail-closed local reuse & verify-before-install ([`scripts/rattle-proofs.sh:104-120,355-363,416-433,471-472`](/scripts/rattle-proofs.sh#L104-L120), [`rattle/bootstrap.sh:78-94,146-158`](/rattle/bootstrap.sh#L78-L94)):**
  - Make `can_reuse_local_rattle()` fail closed unconditionally whenever `rattle/build/rattle.image-hash` is absent (`[[ -x rattle/build/rattle && -f rattle/build/rattle.image-hash ]] || return 1`), matching `can_reuse_local_rattle_dev()`, and set `touched_image_files=1` for `rattle/compiler/backend/abi/tables/{assembly,listings}/*` (which `hash_image()` hashes at [`rattle/bootstrap/steps.sh:424`](/rattle/bootstrap/steps.sh#L424)).
  - Run `check_rattle_stamps` on candidate binaries (`$cache_src` or `build/stage5/rattle`) **before** calling `install_atomic` into `rattle/build/rattle` and **before** `publish_compiler_cache`, so a failed stamp check never leaves a rejected compiler in `build/rattle`.
  - Move `resolve_by_compiler_entry()` into [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh) and call it from both `rattle/bootstrap.sh --from-cache` and `scripts/rattle-proofs.sh` so `--from-cache` honors `by-compiler/<key>.key` and preserves Bazel remote cache hits.
- **3. `.github/workflows/nightly.yml` shallow clone & shared-cache isolation ([`.github/workflows/nightly.yml:41-43,63-101`](/.github/workflows/nightly.yml#L41-L43)):**
  - Set `fetch-depth: 64` (matching `find_verified_seed_in_cache`'s `-n 64` walk) on `actions/checkout` so `git rev-parse HEAD^` and `by-commit/<parent_sha>.key` ancestor resolution execute cleanly (including seamless first-run transition to `latest-main-seed.key`).
  - Keep separate `cache` and `full` concurrency groups; isolate per-mode dev caches (`RATTLE_DEV_CACHE="$HOME/.cache/rattle-async-dev-${mode}"`, `RATTLE_DEV_CARGO_TARGET_DIR="$HOME/.cache/rattle-async-cargo-${mode}"`) and serialize writes to the shared writable `RATTLE_COMPILER_CACHE` via `flock` beside the cache root.
- **4. Multi-worktree cache, locking & trap races ([`rattle/bootstrap-dev.sh:40-43,101-112,147-156`](/rattle/bootstrap-dev.sh#L101-L112), [`rattle/bootstrap/steps.sh:118-126,174,407-414,467-468`](/rattle/bootstrap/steps.sh#L118-L126), [`scripts/rattle-proofs.sh:300-324`](/scripts/rattle-proofs.sh#L300-L324), [`rattle/bootstrap.sh:53,85,91,149`](/rattle/bootstrap.sh#L53)):**
  - Fix destructive publish TOCTOU in `store_dev_entry`, `store_cached_file`, and `publish_compiler_cache`: never `rm -rf "$entry"` if `$entry` was absent before verification; move verified-corrupt entries aside via `mv` to a unique sibling name before deleting so a concurrent publisher's valid entry is never wiped.
  - Touch hit entries' `mtime` in `bootstrap-dev.sh` / `build_antt_dev` and add a reader-safe minimum `mtime` grace window (e.g. 15 minutes) in `prune_dev_cache()` so hot entries evict LRU rather than FIFO and never disappear mid-copy.
  - Make `hash_logic()` write its generated call table inside a `mktemp -d` directory instead of mutating shared `build/call-table` in place; acquire `build/quest-logic-hashes.lock` and use `mktemp` for `.image-hash` / `cache-logic-hashes` in `bootstrap.sh`.
  - In `bootstrap-dev.sh`, close inherited `flock` FD 9 (`9>&-`) inside background `obj_pids` subshells and terminate/reap `obj_pids` in the `EXIT` trap before `rm -rf "$work"`.
- **5. Portability & helper script fixes ([`rattle/bootstrap/export-compiler-mir.sh:11-40`](/rattle/bootstrap/export-compiler-mir.sh#L11-L40), [`rattle/bootstrap/steps.sh:174`](/rattle/bootstrap/steps.sh#L174), [`rattle/bootstrap/recheck/caches.sh:19`](/rattle/bootstrap/recheck/caches.sh#L19), [`rattle/bootstrap/recheck/recheck.sh:27,97`](/rattle/bootstrap/recheck/recheck.sh#L27), [`rattle/bootstrap/mounts/generate.sh:42-52`](/rattle/bootstrap/mounts/generate.sh#L42-L52)):**
  - Fix `export-compiler-mir.sh` on `aarch64-darwin` and nonexistent parent dirs: guard `shopt -s inherit_errexit` for Bash 3.2 (matching `build-static.sh:12`), port `absolute_path()` for nonexistent outputs, and replace GNU-only `sha256sum` / `mv --no-target-directory` with portable equivalents.
  - Run `(cd ../antt && rustc -vV)` in `hash_antt_dev_inputs()` (`steps.sh:174`) so non-Nix `rustup` hosts hash `antt/rust-toolchain.toml`'s toolchain.
  - Fix `recheck/caches.sh:19` so non-compiler programs don't fail silently under `set -e` and logic caches emit in topological order (`checked_linux_logic`, `front_logic`, `backend_logic`, `logic`); sanitize `RUSTFLAGS` / clean up `$own` in `recheck.sh`.
  - Scope constant evaluation inside an associative array (or small Python/awk helper) in `bootstrap/mounts/generate.sh` instead of `printf -v "$name"`, handling uppercase hex (`0xDEAD_BEEF`), global `/g` replacement, and `pub(crate) const`.
- **Verification:**
  - Add automated shell tests (extending `rattle/bootstrap/check-seed.sh` if PR `#201` lands first, or standalone under `rattle/bootstrap/` wired into `[tests.reference-check]` alongside `check-steps.sh`) covering: unlanded-branch `latest-main-seed.key` non-poisoning, dirty-worktree (including untracked files outside `rattle/`) refusal, monotonicity on older `main` commits, ignoring poisoned legacy `latest-seed.key` and newer unlanded dirs, missing `rattle.image-hash` refusal, verify-before-install, `resolve_by_compiler_entry` in `--from-cache`, concurrent `store_cached_file`, `recheck/caches.sh`, `mounts/generate.sh`, and `export-compiler-mir.sh` on Linux and macOS.
  - Run `quest test --tier pr` / `gate` (including seeded 5-stage `stage4 == stage5` bootstrap since `rattle/bootstrap/steps.sh` changes) on `x86_64-linux` and verify `export-compiler-mir.sh` + `bootstrap-static` on `aarch64-darwin`.

## Closes

- [#200](https://github.com/kixel-ai/rattle/issues/200)

## Related

- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - active PR `#201` also modifies `rattle/bootstrap/steps.sh` and `scripts/rattle-proofs.sh`; coordinate on `find_verified_seed_in_cache` and `check-seed.sh`
- [Share Bazel disk cache across worktrees and add guarded RATTLE_COMPILER_CACHE default](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) - sibling `m1` cache sharing quest (`#180`)
- [Fix Bazel NixOS portability, overflow-checks, thread scheduling, lemmas_test, and tool gates](/quest/m1/fix-bazel-portability-threads-processor-and-notes.md) - companion `m1` zero-bootstrap Bazel/gate quest

## Hosts

- linux
- x86_64 - tests `rattle-proofs.sh`, `bootstrap*.sh`, seed isolation, `recheck/caches.sh`, `mounts/generate.sh`, and seeded 5-stage `stage4 == stage5` bootstrap
- macos - verifies `export-compiler-mir.sh` and `bootstrap-static` on Bash 3.2 / BSD tools
