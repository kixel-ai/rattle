# [S] Narrow 5-stage bootstrap triggers and defer 5-stage PR checks to gate

## Goal

Eliminate **~250–400 CPU-h/week** of wasted 5-stage bootstrap compute and `exit 124` (55-minute `quest gate` default timeout) incineration by: (1) narrowing `touched_bootstrap` in [`scripts/rattle-proofs.sh:74`](/scripts/rattle-proofs.sh#L74), `commit_diff_changes_compiler()` / `hash_image()` / `hash_antt_dev_inputs()` in [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh), and [`.github/workflows/nightly.yml:17-34`](/.github/workflows/nightly.yml#L17-L34) so non-bootstrap scripts and `bootstrap/image/static/**` never trigger 5-stage bootstraps or invalidate the PGO `image` cache, (2) running 1-stage `rattle-dev` (or a fast 2-stage `stage1 → stage2` migration smoke check when `intrinsics*` or `cli/bootstrap` changed) in `tier = pr` while keeping full pre-change seeded 5-stage `stage4 == stage5` verification strictly enforced in `tier = gate`, `nightly`, and `release-gate`, (3) updating the matching `Bootstrap migrations` line in [`AGENTS.md`](/AGENTS.md), and (4) configuring appropriate task timeouts so legitimate long proof/bootstrap runs do not burn 15+ CPU-h only to die at minute 55 (`exit 124`).

Non-goals: weakening or skipping pre-change seeded 5-stage `stage4 == stage5` verification in `tier = gate` (`Queue / Check`), `tier = nightly`, or `release-gate` (no bootstrap/intrinsic migration can land on `main` without passing seeded 5-stage `stage4 == stage5`), or duplicating [`/quest/m1/auto-select-built-antt-and-rattle-in-bazel.md`](/quest/m1/auto-select-built-antt-and-rattle-in-bazel.md) (`--from-scratch` guard on bare `./bootstrap.sh`) or [PR #201](https://github.com/kixel-ai/rattle/pull/201).

## Plan

Decided 2027-01-01 (Maintainer, `/quest-plan` CPU-first dev-cycle audit): ✅ narrow `touched_bootstrap` / `hash_image` / `hash_antt_dev_inputs` / `nightly.yml` triggers to actual Stages 1–5 inputs, defer full 5-stage `stage4 == stage5` determinism from local `tier = pr` to `tier = gate` + `nightly` + `release-gate` (keeping a fast 2-stage `stage1 → stage2` smoke check in `tier = pr` for intrinsic/bootstrap-CLI/emitter migrations), and update [`AGENTS.md`](/AGENTS.md) to match (rejected: keeping 5-stage in `tier = pr` with narrowed triggers and a longer timeout; continuing to run 45-minute 5-stage O3+PGO bootstraps on every local `tier = pr` run and on non-bootstrap script edits like `check-static.sh`/`export-compiler-mir.sh`/`recheck/*` — in 48h telemetry alone, `exit 124` 55m timeouts incinerated **246.6 CPU-h** [132.2 CPU-h in 19 `rattle-proofs` runs + 60.6 CPU-h in `with-fhs` + 53.8 CPU-h in `quest test`], and 7d agent `bootstrap.sh` burned **127.5 CPU-h**; rejected leaving `AGENTS.md` out of sync with `scripts/rattle-proofs.sh`).

- **Narrow `touched_bootstrap` and exclude non-Stages-1–5 files from `hash_image()` / `hash_antt_dev_inputs()` ([`scripts/rattle-proofs.sh:74`](/scripts/rattle-proofs.sh#L74), [`rattle/bootstrap/steps.sh:180,370-371,498`](/rattle/bootstrap/steps.sh#L498), [`.github/workflows/nightly.yml:17-34`](/.github/workflows/nightly.yml#L17-L34)):**
  - Today `scripts/rattle-proofs.sh:74` matches `rattle/bootstrap/*` and `steps.sh:498` hashes all of `bootstrap/image` (including `bootstrap/image/static/**`), so editing `check-static.sh`, `build-static.sh`, `export-compiler-mir.sh`, `check-steps.sh`, `check-seed.sh`, `check-image-cache.sh`, `notices*`, `pack-checked.sh`, `bootstrap/recheck/**`, `bootstrap/proof/**`, or `bootstrap/image/static/**` falsely triggers a 45m 5-stage bootstrap AND invalidates the PGO `image` and `antt-dev` caches.
  - Restrict `touched_bootstrap` (and align `commit_diff_changes_compiler()` + `nightly.yml` `paths`) to ONLY files that participate in Stages 1–5:
    - `rattle/bootstrap.sh`, `rattle/bootstrap/steps.sh`, `rattle/bootstrap/for-musl.sh`, `rattle/bootstrap/image/Cargo.toml`, `rattle/bootstrap/image/*.rs`, `rattle/bootstrap/image/antt.profdata.gz`, `rattle/bootstrap/image/for-antt/**`, `rattle/bootstrap/backend/**`, `rattle/bootstrap/mounts/**`, `rattle/bootstrap/{skipped,uncompiled,imports}`, `rattle/reference/**`, `rattle/compiler/cli/**`, `rattle/compiler/lower/src/built_in.rt`, `rattle/compiler/lower/src/emitter*`, `rattle/library/core/src/intrinsics*`, and matching `rattle/third_party/*` paths.
  - Exclude `bootstrap/image/static/**` from `find -L ... bootstrap/image` in `hash_image()` (`steps.sh:498`) and `hash_antt_dev_inputs()` (`steps.sh:180`) (neither `build_image` nor `build_antt_dev` reads `bootstrap/image/static/`).
  - Add a mechanical shell check (alongside `rattle/bootstrap/check-steps.sh`) asserting that every `bootstrap/` path referenced by `bootstrap.sh` and Stages 1–5 of `steps.sh` is covered by `touched_bootstrap`, while `check-static.sh`, `build-static.sh`, `export-compiler-mir.sh`, `bootstrap/image/static/**`, and `bootstrap/recheck/**` are excluded.
- **Defer full 5-stage `stage4 == stage5` from `tier = pr` to `tier = gate` + `nightly` + `release-gate` ([`scripts/rattle-proofs.sh:390-414`](/scripts/rattle-proofs.sh#L390-L414)):**
  - Today `scripts/rattle-proofs.sh:390` runs full 5-stage `./bootstrap.sh "$seed"` on `tier = pr` whenever `touched_bootstrap=1`, frequently colliding with `quest gate`'s 55m timeout (`exit 124`) and discarding all compute.
  - Change `scripts/rattle-proofs.sh:390` so:
    - `tier = gate` (when `touched_bootstrap=1`) and `tier = nightly` ALWAYS run the full seeded 5-stage `stage4 == stage5` bootstrap (with exact merge-base seed enforcement on `QUEST_LAND_BASE`, zero weakening of landing guarantees).
    - `tier = pr` (when `touched_bootstrap=1`) runs a fast migration check instead of 5 stages:
      - If `rattle/library/core/src/intrinsics*`, `rattle/compiler/cli/bootstrap/*`, or `rattle/compiler/lower/src/{built_in.rt,emitter*}` changed, run a lightweight 2-stage `stage1 → stage2` compile smoke test from the cached pre-change seed (verifying the seed compiles Stage 1 and Stage 1 compiles Stage 2, skipping the 22.5m PGO `image` rebuild and Stage 3/4/5 O3 fixpoint, and then using `rattle-dev` for PR-tier Bazel proofs).
      - Otherwise (e.g. `steps.sh` or `compiler/cli/rattle` edits), build 1-stage `rattle-dev` for PR-tier Bazel proofs and print a clear note that `tier = gate` enforces full 5-stage `stage4 == stage5`.
- **Update [`AGENTS.md`](/AGENTS.md) to match (maintainer-approved required step):**
  - Update the `Bootstrap migrations` bullet in [`AGENTS.md`](/AGENTS.md) to document the exact narrowed Stages 1–5 paths and state that `tier = pr` runs a fast 1-stage/2-stage migration check while `tier = gate` (merge queue) and `tier = nightly` enforce the full pre-change seeded 5-stage `stage4 == stage5` bootstrap (preventing agents from manually launching redundant 45m `./bootstrap.sh` runs during PR iteration).
- **Eliminate `exit 124` 55-minute timeout incineration on `rattle-proofs` ([`quest.toml:165-213`](/quest.toml#L165-L213)):**
  - Check whether `quest.toml` supports a per-task `timeout` field on `[tests.rattle-proofs]` (if supported, raise it to `"120m"` for `gate`/5-stage runs so legitimate multi-crate runs finish rather than being killed at 55m after burning 15+ CPU-h; if unsupported, file the `kixel-ai/quest` follow-up issue in PR `## Follow-ups`).
  - Fail fast before starting any Bazel build if a required seed is missing or inputs are invalid (never burn 55m before discovering a configuration error).
- **Verification:**
  - Verify the mechanical path-coverage test confirms every Stages 1–5 input stays in `touched_bootstrap` while `check-static.sh`, `build-static.sh`, `export-compiler-mir.sh`, `bootstrap/image/static/*`, and `bootstrap/recheck/*` do not trigger `touched_bootstrap=1` or mutate `hash_image()` / `hash_antt_dev_inputs()`.
  - Test `scripts/rattle-proofs.sh pr` on (a) a `bootstrap/check-static.sh` edit (reuses cached `main` compiler in <5s, zero bootstrap), (b) a `compiler/cli/rattle` edit (1-stage `rattle-dev`, zero 5-stage), and (c) a `library/core/src/intrinsics.rt` edit (runs fast 2-stage smoke + `rattle-dev`), while confirming `scripts/rattle-proofs.sh gate` still runs full 5-stage `stage4 == stage5` on (b) and (c).
  - Run `quest test --tier gate` on `x86_64-linux` and `bootstrap-static` on `aarch64-darwin`.

## Related

- [Fix bootstrap/cache races, fail-open image-hash checks, nightly shallow clone, and macOS export portability](/quest/m1/harden-bootstrap-cache-races-and-nightly.md) - sibling `steps.sh` and `nightly.yml` quest
- [Auto-select prebuilt antt and active rattle compiler in rattle/user.bazelrc and guard unseeded bootstrap](/quest/m1/auto-select-built-antt-and-rattle-in-bazel.md) - guards bare unseeded `./bootstrap.sh` behind `--from-scratch`

## Hosts

- linux
- x86_64 - verifies narrowed `touched_bootstrap` / `hash_image` triggers, 2-stage `tier = pr` migration smoke vs 5-stage `tier = gate`, and `rattle-proofs`
- macos - runs `bootstrap-static` triggered by `rattle/bootstrap/steps.sh`
