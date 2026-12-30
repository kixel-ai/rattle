# [M] Add merge-queue CI workflows for quest-land enrollment

## Goal

Add `.github/workflows/queue.yml` and reusable `.github/workflows/queue-build.yml` running `quest-queue/main/candidate` on `azure-x64`'s `[self-hosted, Linux, X64, public]` runners with an isolated rattle-queue-only `RATTLE_COMPILER_CACHE` and bounded seeded bootstrap on cache miss (zero proof-gate bypass) so [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005) can enroll `kixel-ai/rattle` in `quest-land`.

Non-goals: landing the cross-repo `quest-land.toml` / `ci-public-workflows.nix` / `repo_settings.py` / `quest-land.nix` enrollment or live canary (tracked in [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005)), skipping `[tests.rattle-proofs]` or running proofs on `ubuntu-latest`, adding PR-triggered CI (`quest.toml` keeps `ci = false` and pull requests run no CI), or editing `rattle/compiler/`, `rattle/library/`, or `rattle/logic/`.

## Plan

Decided 2026-12-29 (maintainer, `/quest-import` `#122`): ✅ two-file `queue.yml` + `queue-build.yml@main` on `[self-hosted, Linux, X64, public]` with check `Queue / Check` and hosted `post` telemetry, sequenced after PRs `#62` and `#101` (with PR `#76`'s shared compiler cache already landed) (rejected: single `merge_group` + `concurrency:` workflow from `#122`'s original draft because `ci-slot/admit-job.nix` rejects `merge_group` on public slots, `public.kixel-ai` allowlists only `queue-build.yml@refs/heads/main`, and `concurrency:` lets stale reruns cancel active candidates on shared `quest-queue/main/candidate`; rejected: landing before `#62`/`#101`; rejected: skipping `rattle-proofs` or running on `ubuntu-latest`; rejected: closing `#122`).

- **Add `.github/workflows/queue.yml` (caller + hosted telemetry):**
  - Trigger only on `on: push: branches: [quest-queue/main/candidate]` with read-only `permissions: { contents: read, pull-requests: read }` and **no `concurrency:` block** (so stale reruns cannot cancel an active `quest-land` candidate on the shared branch).
  - Call `kixel-ai/rattle/.github/workflows/queue-build.yml@main` for the `Queue` job (matching `kixel-ai/swole`, `kixel-ai/rind`, `kixel-ai/klaw`, and `moq-dev/metrics`).
  - Include the hosted `post` telemetry job reporting candidate run status to `kixel.quest`.
- **Add `.github/workflows/queue-build.yml` (reusable self-hosted check workflow):**
  - Trigger on `on: workflow_call:` with strict branch/event protection guard:
    `github.repository == 'kixel-ai/rattle' && github.event_name == 'push' && !github.event.deleted && github.ref_protected && github.ref == 'refs/heads/quest-queue/main/candidate'`.
  - Target `runs-on: [self-hosted, Linux, X64, public]` (per `HOSTS.md`, `rattle` requires `azure-x64`, `x86_64`, and >64 GiB RAM).
  - Run pinned `kixel-ai/quest/.github/actions/queue-run@<sha>` with `check-picks: "true"` and `QUEST_GATE_PRIORITY: 1`, publishing the stable check context `Queue / Check`.
- **Provision candidate `rattle/build/rattle` via a read-only isolated queue cache and trusted post-land publish (no proof-stamp bypass):**
  - Per [`rattle/README.md`](/rattle/README.md#building-from-source), `RATTLE_COMPILER_CACHE` MUST NOT be shared or writable by untrusted/candidate code on the `[self-hosted, Linux, X64, public]` runner pool because [`quest.toml`](/quest.toml)'s stamp checks only inspect hashes and strings reported by the binary itself. Require [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005) to provision a dedicated **rattle-queue-only** cache directory on `azure-x64` that is **mounted read-only (`ro`) for every step that executes candidate code** (including `./bootstrap.sh`, `quest test`, and any candidate build/test script), so a rejected or malicious candidate can never overwrite `$RATTLE_COMPILER_CACHE/<main key>/rattle` or its `rattle.sha256` sidecar.
  - On a cache hit in that read-only cache (candidate does not change AnTT, compiler, logic, or image inputs), reuse the verified cached `rattle` entry via PR `#76`'s `RATTLE_COMPILER_CACHE` support (`9dcd1d3e3`; [`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L24-L34), [`quest.toml`](/quest.toml)).
  - On a cache miss (fresh queue checkouts have no local `rattle/build/rattle`, and an unseeded `./bootstrap.sh` takes 4–6 hours per [`rattle/README.md`](/rattle/README.md#building-from-source), exceeding the 150–180 minute `quest-land.nix` timeout), resolve the trusted seed compiler by content-addressed key for the candidate's `origin/main` merge base from the read-only isolated cache (verifying its `rattle.sha256` sidecar before use) and run `./bootstrap.sh "$seed_rattle"` with `RATTLE_COMPILER_CACHE=""` (explicitly disabling both cache reads and publishes, rather than leaving it unset, so it builds strictly into the candidate's ephemeral per-run workspace using PR `#62`'s memory bounds [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md) inside PR `#101`'s canonical NixOS FHS shell (`rattle-fhs`, [`flake.nix`](/flake.nix))).
  - Publish new verified `rattle` + `rattle.sha256` entries (`stage4 == stage5`) into the isolated cache **exclusively from a separate trusted post-land step** (e.g. a protected `on: push: branches: [main]` job or trusted host-side publisher running only on landed `main` after the gate passes, writing only to its new content-addressed key and never giving candidate execution write access to the cache directory).
  - Fail loud with an actionable error (never silently falling back to a 4–6 hour unseeded stage-0 bootstrap) if no verified `origin/main` seed exists in the read-only cache (e.g., before initial seeding during `dotfiles#2005` canary setup or after an out-of-queue `main` change) or if the `origin/main` seed fails stage 1 due to a bootstrap-breaking change documented in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md#L21-L39) (requiring the documented two-step migration commit to be built/seeded first).
  - Run `quest test --tier gate` on the candidate tree; never bypass `[tests.rattle-proofs]` stamp verification in [`quest.toml`](/quest.toml).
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

- [Share Bazel disk cache across worktrees and add guarded RATTLE_COMPILER_CACHE default](/quest/m1/share-bazel-disk-cache-and-compiler-cache-default.md) - requires explicit `RATTLE_COMPILER_CACHE=""` (plus `CI`/`GITHUB_ACTIONS` default suppression) so candidate bootstrap runs never read or publish to a host default compiler cache
- [kixel-ai/dotfiles#2005](https://github.com/kixel-ai/dotfiles/issues/2005) - cross-repo `quest-land.toml`, `ci-public-workflows.nix` (`public.kixel-ai` allowlist), `py/dotfiles/cli/repo_settings.py` (`PINNED_GROUPS`), `nixos/modules/quest-land.nix` (`timeout` >= 150–180 min + small `batchSize`), and live canary enrollment

## Hosts

- linux
- x86_64 - validates workflow runner targeting, `RATTLE_COMPILER_CACHE` seeding, and bounded bootstrap on `azure-x64`
