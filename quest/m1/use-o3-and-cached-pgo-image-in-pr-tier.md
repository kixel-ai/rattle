# [S] Use cached PGO image and O3 rattle-dev with crate caching in tier = pr

## Goal

Cut local PR and ad-hoc proving CPU burn by **~2.7×** (targeting **~800–1,400+ CPU-h/week** saved on `azure-x64`) by letting [`rattle/bootstrap-dev.sh`](/rattle/bootstrap-dev.sh) reuse the verified cached PGO `image` (`--reuse-image-cache`) in `tier = pr`, switching `tier = pr` compiler/logic/AnTT builds from `--baseline` non-LTO to 1-stage `-O3 --profile`, and adding content-addressed per-crate `-O3` caching inside `RATTLE_DEV_CACHE` so incremental 1-crate compiler edits rebuild an `-O3` + PGO-`image` `rattle-dev` in seconds rather than compiling a 610s baseline image from scratch.

Non-goals: reading `RATTLE_COMPILER_CACHE/image/` during unseeded `./bootstrap.sh`, direct developer `./bootstrap.sh <seed>`, or `tier = nightly` runs (which must always rebuild the PGO `image` from source), removing `--baseline` as an explicit developer flag (`./bootstrap.sh --dev --baseline`), weakening SHA-256 / AnTT source-stamp / `overflow-checks` / `debug-assertions` verification, or duplicating [`/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md`](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) (PR `#201`, which introduces `--optimize` and `--reuse-image-cache` for `tier = gate` only).

## Plan

Decided 2027-01-01 (Maintainer, `/quest-plan` CPU-first dev-cycle audit): ✅ extend PR `#201`'s `--reuse-image-cache` + 1-stage `-O3 --profile` build to `tier = pr` and add content-addressed per-crate O3 caching in `RATTLE_DEV_CACHE`, gated on a Step-0 paired PR-tier CPU measurement (overriding PR `#201`'s `tier = gate`-only image-cache restriction while keeping unseeded `./bootstrap.sh`, direct `./bootstrap.sh <seed>`, and `tier = nightly` strictly no-cache from source; rejected: keeping `tier = pr` permanently on `--baseline` non-LTO `rattle-dev`, where PR `#201`'s Step 0 benchmark proved 1-stage O3 + cached PGO `image` builds **4.7× faster** [131s vs 610s cold baseline] and uses **2.7× less proving CPU** [27,370s vs 74,333s], while 48h telemetry showed 933.9 CPU-h in ad-hoc `with-fhs` and 254.8 CPU-h in `rattle-proofs` with 132.2 CPU-h wasted on 55m `exit 124` timeouts).

- **Step 0 — Paired PR-tier CPU & wall benchmark (stop/pivot condition):**
  - After PR `#201` lands, run a paired comparison on `x86_64-linux` for a representative `tier = pr` diff (a 1-line edit in a mid-graph compiler crate proving `//library/core` + that crate's `*_test`, both cold worktree and warm `RATTLE_DEV_CACHE`):
    1. `--baseline` without `--reuse-image-cache` (current `tier = pr`),
    2. `--baseline --reuse-image-cache`, and
    3. `--optimize --reuse-image-cache` (cold and warm per-crate O3 cache).
  - Measure build CPU-seconds, Bazel proof CPU-seconds, total CPU-seconds, wall time, and peak cgroup RSS. Proceed with switching `tier = pr` default to `--optimize --reuse-image-cache` only when total CPU-seconds drops by ≥25% on representative `tier = pr` diffs (otherwise pivot to `--baseline --reuse-image-cache` for tiny 1-target diffs and `--optimize --reuse-image-cache` whenever `//library/core` or ≥2 proof targets are selected).
- **Allow `--reuse-image-cache` in both `--baseline` and `--optimize` modes ([`rattle/bootstrap-dev.sh`](/rattle/bootstrap-dev.sh)):**
  - Relax PR `#201`'s `[ "$mode" = optimize ] || usage` guard on `--reuse-image-cache` so any dev build (`--optimize` or `--baseline`) can link the verified cached PGO `image` from `RATTLE_COMPILER_CACHE/image/<image_key>` in `<1s` whenever `antt/`, `compiler/antt-facade/`, and `antt.shims`/`rattle.imports` match `hash_pgo_image_inputs` (verified fail-closed via SHA-256 sidecar + AnTT source stamp; falling back cleanly to the incremental `dev_target` Rust build when `RATTLE_COMPILER_CACHE` is unset or `antt/` changed).
  - Keep unseeded `./bootstrap.sh`, direct `./bootstrap.sh <seed>`, and `tier = nightly` strictly no-cache from source.
- **Content-addressed per-crate `-O3` caching in `RATTLE_DEV_CACHE` ([`rattle/bootstrap-dev.sh`](/rattle/bootstrap-dev.sh), [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh)):**
  - Today PR `#201`'s `mode = optimize` invokes `optimize` across all ~140 compiler crates from scratch on every run (~131s cold), ignoring `RATTLE_DEV_CACHE`.
  - Add a separate content-addressed namespace `$cache_root/o3/<id>/<key>` (never colliding with baseline `$cache_root/<id>/<key>`) keyed by a Merkle hash of:
    - `common` (`seed_sha`, `mode=optimize`, `bootstrap-dev.sh`, `steps.sh`, `mounts/generate.sh`, and `compiler/cli/rattle/profile.txt`),
    - `$crate`, `$src`, direct `dependencies`' O3 keys (which by topological induction hash the full transitive closure of `.bodies` inputs read by `optimize_crate`), and all files under `${src%/*}`.
  - Cache `<id>.{interface,codegen-interface,bodies,object}` with `outputs.sha256` verification and safe atomic publish (respecting [`/quest/m1/harden-bootstrap-cache-races-and-nightly.md`](/quest/m1/harden-bootstrap-cache-races-and-nightly.md)'s non-destructive publish and mtime touch rules so concurrent worktrees never race or evict hot entries).
  - On a cache hit, copy `<id>.{interface,codegen-interface,bodies,object}` into `$work/` (skipping both `bodies` generation and `-O3` `optimize_crate`); on a miss, generate `interface`, `codegen-interface`, `bodies`, and run bounded parallel `optimize_crate ... -O3 --profile compiler/cli/rattle/profile.txt` (`CRATE_JOBS=$crate_jobs`), verifying post-compile `after_key == key` before storing.
- **Switch `scripts/rattle-proofs.sh` `tier = pr` to `--optimize --reuse-image-cache` ([`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh)):**
  - In `scripts/rattle-proofs.sh`, pass `--optimize` (and `--reuse-image-cache` whenever `RATTLE_COMPILER_CACHE` is set) for `tier = pr` compiler/logic/AnTT builds as well as `tier = gate`, while preserving explicit `./bootstrap.sh --dev --baseline` for baseline-codegen debugging.
  - Ensure `rattle/build/rattle-dev.image-hash` encodes `mode` + `image_key` so switching between baseline and O3 (or between cached PGO image and local dev image) never reuses a mismatched binary.
- **Verification:**
  - Record Step-0 paired CPU/wall/RSS numbers in [`rattle/docs/bootstrap-spike.md`](/rattle/docs/bootstrap-spike.md).
  - Add shell regression tests verifying: (a) per-crate O3 cache hit on a 1-crate leaf edit compiles only the edited crate and its dependents, (b) editing `profile.txt` or a transitive dependency invalidates downstream O3 cache entries cleanly, (c) corrupt `outputs.sha256` or mid-build source edit fails closed without publishing, and (d) direct `./bootstrap.sh <seed>` still never reads `RATTLE_COMPILER_CACHE/image/`.
  - Run `quest test --tier pr` on `x86_64-linux` (and `bootstrap-static` if `steps.sh` changes) confirming zero regressions.

## Required

- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - introduces `--optimize`, `--reuse-image-cache`, and `RATTLE_COMPILER_CACHE/image/` in PR `#201`

## Related

- [Fix bootstrap/cache races, fail-open image-hash checks, nightly shallow clone, and macOS export portability](/quest/m1/harden-bootstrap-cache-races-and-nightly.md) - coordinates safe atomic `RATTLE_DEV_CACHE` publish and LRU `mtime` touch rules
- [Share Bazel disk cache across worktrees and add guarded RATTLE_COMPILER_CACHE default](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) - surfaces `RATTLE_COMPILER_CACHE` automatically on local hosts so `tier = pr` gets cached PGO image hits without manual env exports
- [Auto-select prebuilt antt and active rattle compiler in rattle/user.bazelrc and guard unseeded bootstrap](/quest/m1/auto-select-built-antt-and-rattle-in-bazel.md) - routes ad-hoc `bazel` / `with-fhs` worktree runs to the newly built `-O3` `rattle-dev` automatically

## Hosts

- linux
- x86_64 - benchmarks paired `tier = pr` baseline vs O3+cached-image CPU-seconds and verifies per-crate O3 `RATTLE_DEV_CACHE` invalidation and `rattle-proofs`
