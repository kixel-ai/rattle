# [M] Add merge-queue CI workflows for quest-land enrollment

## Goal

Add `.github/workflows/queue.yml` and reusable `.github/workflows/queue-build.yml` running `quest-queue/main/candidate` on `azure-x64`'s `[self-hosted, Linux, X64, public]` runners with an isolated rattle-queue-only `RATTLE_COMPILER_CACHE` and bounded seeded bootstrap on cache miss (zero proof-gate bypass) so [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005) can enroll `kixel-ai/rattle` in `quest-land`.

Non-goals: landing the cross-repo `quest-land.toml` / `ci-public-workflows.nix` / `repo_settings.py` / `quest-land.nix` enrollment or live canary (tracked in [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005)), skipping `[tests.rattle-proofs]` or running proofs on `ubuntu-latest`, adding PR-triggered CI (`quest.toml` keeps `ci = false` and pull requests run no CI), or editing `rattle/compiler/`, `rattle/library/`, or `rattle/logic/`.

## Plan

Decided 2026-12-29 (maintainer, `/quest-import` `#122`): ✅ two-file `queue.yml` + `queue-build.yml@main` on `[self-hosted, Linux, X64, public]` with check `Queue / Check`, sequenced after PRs `#62` and `#101` (with PR `#76`'s shared compiler cache already landed) (rejected: single `merge_group` + `concurrency:` workflow from `#122`'s original draft because `ci-slot/admit-job.nix` rejects `merge_group` on public slots, `public.kixel-ai` allowlists only `queue-build.yml@refs/heads/main`, and `concurrency:` lets stale reruns cancel active candidates on shared `quest-queue/main/candidate`; rejected: landing before `#62`/`#101`; rejected: skipping `rattle-proofs` or running on `ubuntu-latest`; rejected: closing `#122`).

Updated 2026-12-30 (maintainer, PR landing speedup): ✅ tier verification across PRs, batched `quest-land` queue candidates (up to 8 PRs per batch), and nightly `main` (`nightly.yml` on `[self-hosted, Linux, X64, public-async, azure-x64]`):
- **Pin `azure-x64`** in both `queue-build.yml` and `nightly.yml` so 64 GiB workstations in `public`/`public-async` never receive `rattle` proof jobs.
- **No hosted `post` job in `queue.yml`**, matching enrolled sibling repos (`kixel-ai/rind`, `kixel-ai/swole`, `kixel-ai/klaw`) so candidate checks report `Queue / Check` directly without waiting on a hosted runner.
- **Strictly read-only shared compiler and Bazel caches on `queue-build.yml`** (`RATTLE_COMPILER_CACHE=/var/cache/ci-shared/kx-compiler` and `RATTLE_BAZEL_REMOTE_CACHE=http://127.0.0.1:8339/bazel` with `RATTLE_BAZEL_REMOTE_UPLOAD=0`, published only by `nightly.yml` on `main` and enforced read-only by the host slot mount / forwarder), with ephemeral per-run dev/Cargo/Bazel directories so a rejected candidate can never poison a later candidate.
- **Tiered compiler provisioning in `scripts/rattle-proofs.sh`:** library/tools/tests-only batches reuse `RATTLE_COMPILER_CACHE/by-compiler` with 0s rebuild; ordinary compiler/logic/AnTT batches build 1-stage `build/rattle-dev` and run the full proof suite (`//library/*`, `//compiler:proved`, `//compiler:verdicts`, CLI/format/stack-depth tests); bootstrap/reference/CLI/intrinsic batches and nightly `main` runs always execute a full 5-stage byte-identical `stage4 == stage5` seeded bootstrap (using the exact `origin/main` merge-base seed via `by-commit/<sha>.key` in the queue).

- **Add `.github/workflows/queue.yml` (caller workflow):**
  - Trigger only on `on: push: branches: [quest-queue/main/candidate]` with read-only `permissions: { contents: read, pull-requests: read }` and **no `concurrency:` block** (so stale reruns cannot cancel an active `quest-land` candidate on the shared branch).
  - Call `kixel-ai/rattle/.github/workflows/queue-build.yml@main` for the `Queue` job with no hosted `post` job (matching `kixel-ai/swole`, `kixel-ai/rind`, and `kixel-ai/klaw`).
- **Add `.github/workflows/queue-build.yml` (reusable self-hosted check workflow):**
  - Trigger on `on: workflow_call:` with strict branch/event protection guard:
    `github.repository == 'kixel-ai/rattle' && github.event_name == 'push' && !github.event.deleted && github.ref_protected && github.ref == 'refs/heads/quest-queue/main/candidate'`.
  - Target `runs-on: [self-hosted, Linux, X64, public, azure-x64]` (per `HOSTS.md`, `rattle` requires `azure-x64`, `x86_64`, and >64 GiB RAM).
  - Run pinned `kixel-ai/quest/.github/actions/queue-run@<sha>` with `check-picks: "true"`, `QUEST_GATE_PRIORITY: 1`, and `RATTLE_BAZEL_OUTPUT_BASE="$RUNNER_TEMP/bazel-out" nix develop --command just ci`, publishing the stable check context `Queue / Check`.
- **Add `.github/workflows/nightly.yml` (trusted `main`-only 5-stage bootstrap, proof suite, and cache publisher):**
  - Trigger on nightly `schedule`, `workflow_dispatch` (`full` or `cache-only`), and `push` to `main` touching compiler/AnTT/logic/bootstrap/reference/intrinsic/Bazel/`x86-model` paths, running on `[self-hosted, Linux, X64, public-async, azure-x64]`.
  - Mount `RATTLE_COMPILER_CACHE=/var/cache/ci-shared/kx-compiler` read-write exclusively on trusted `main`-only async slots; publish verified `stage4 == stage5` binaries under full, `by-compiler`, and `by-commit/<sha>.key` keys plus the matching `antt-dev` helper binary.
- **Provision candidate `rattle/build/rattle` via a strictly read-only shared compiler cache and ephemeral per-run candidate workspaces (no proof-stamp bypass):**
  - Per [`rattle/README.md`](/rattle/README.md#building-from-source), `RATTLE_COMPILER_CACHE` MUST NOT be writable by untrusted/candidate code on `[self-hosted, Linux, X64, public, azure-x64]`. Require [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005) to mount `/var/cache/ci-shared/kx-compiler` **read-only (`ro`)** on `kx-public*` and keep candidate dev, Cargo, and Bazel outputs (`RATTLE_DEV_CACHE=""`, `RATTLE_BAZEL_DISK_CACHE=""`, `RATTLE_BAZEL_OUTPUT_BASE="$RUNNER_TEMP/bazel-out"`) strictly ephemeral per run.
  - On library/tools/tests-only batches (`touched_compiler_or_logic=0`), reuse the verified cached `rattle` entry via `RATTLE_COMPILER_CACHE` (`full_key` or `by-compiler/<compiler-only-key>`) with 0s rebuild and verify AnTT + stated logic stamps fail-closed.
  - On ordinary compiler/logic/AnTT batches (`touched_compiler_or_logic=1`, `touched_bootstrap=0`), build fast 1-stage `build/rattle-dev` inside the candidate's ephemeral workspace — preferring the merge-base seed in `kx-compiler` and falling back to the latest verified `main` seed (`latest-seed.key`) so consecutive non-migration compiler batches are not stalled 45 minutes behind `nightly.yml`'s async cache refresh — verify AnTT/logic/compiler stamps fail-closed, and prove the full `gate` suite (`//library/*`, `//compiler:proved`, `//compiler:verdicts`, CLI/format/stack-depth + touched test packages).
  - On bootstrap/reference/CLI/intrinsic batches (`touched_bootstrap=1`), fail closed if `QUEST_LAND_BASE` cannot resolve its merge base, strictly require the verified seed for the candidate's exact `origin/main` merge base (`by-commit/<sha>.key` or compiler-equivalent ancestor, failing loud if unavailable), and always execute a real 5-stage `stage4 == stage5` `./bootstrap.sh "$seed"` in the ephemeral workspace before proving the full `gate` suite.
  - Run `just ci` (`quest test --tier gate`) on the candidate tree; never bypass `[tests.rattle-proofs]` stamp verification in [`quest.toml`](/quest.toml).
- **Coordinate `.githooks/pre-push` removal with [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005):**
  - Keep [`.githooks/pre-push`](/.githooks/pre-push) intact in this PR until [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005) enrolls `kixel-ai/rattle` (`quest-land.toml`, `ci-public-workflows.nix` `public.kixel-ai` allowlist, `py/dotfiles/cli/repo_settings.py` `PINNED_GROUPS`, `nixos/modules/quest-land.nix` elevated `timeout` >= 150–180 min + small `batchSize`), runs `repo-settings apply`, and passes a live canary; then remove `.githooks/pre-push` in the enrollment follow-up to clear `hook_drift`.
- **Verification & review gate:**
  - Make zero edits to `rattle/compiler/`, `rattle/library/`, or `rattle/logic/`.
  - Validate workflow YAML syntax, strict `if:` guard, pinned action SHAs (no floating tags), read-only permissions, absence of `concurrency:`, read-only cache mount during candidate execution + trusted post-land publish separation, and both cache-hit reuse and cache-miss seeded bootstrap (`./bootstrap.sh "$seed_rattle"` plus fail-loud behavior when no compatible seed exists) on `azure-x64`.
  - Note: this PR touches self-hosted workflow trust boundaries (requires `ask_human` on merge).

## Required

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - bounds Bazel/Cargo build memory on shared `azure-x64` `kx-public` slots (PR `#62`)

## Closes

- [#122](https://github.com/kixel-ai/rattle/issues/122)

## Related

- [Share Bazel disk cache across worktrees and add guarded RATTLE_COMPILER_CACHE default](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) - queue workflows set an explicit read-only `RATTLE_COMPILER_CACHE=/var/cache/ci-shared/kx-compiler` (and `RATTLE_DEV_CACHE=""`, `RATTLE_BAZEL_DISK_CACHE=""`) so candidate runs read only trusted `main` compilers and never publish or read a host default cache
- [kixel-ai/dotfiles#2005](https://github.com/kixel-ai/dotfiles/issues/2005) - cross-repo `quest-land.toml`, `ci-public-workflows.nix` (`public.kixel-ai` allowlist), `py/dotfiles/cli/repo_settings.py` (`PINNED_GROUPS`), `nixos/modules/quest-land.nix` (`timeout` >= 150–180 min + small `batchSize`), and live canary enrollment

## Hosts

- linux
- x86_64 - validates workflow runner targeting, `RATTLE_COMPILER_CACHE` seeding, and bounded bootstrap on `azure-x64`
