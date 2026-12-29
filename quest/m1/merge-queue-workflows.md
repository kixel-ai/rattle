# [M] Add merge-queue CI workflows for quest-land enrollment

## Goal

Add `.github/workflows/queue.yml` and reusable `.github/workflows/queue-build.yml` running `quest-queue/main/candidate` on `azure-x64`'s `[self-hosted, Linux, X64, public]` runners with verified `RATTLE_COMPILER_CACHE` seeding and bounded bootstrap on cache miss (zero proof-gate bypass) so [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005) can enroll `kixel-ai/rattle` in `quest-land`.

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
- **Provision candidate `rattle/build/rattle` without bypassing proof stamps:**
  - Reuse the verified `RATTLE_COMPILER_CACHE` support already landed in PR `#76` (`9dcd1d3e3`; [`rattle/bootstrap.sh`](/rattle/bootstrap.sh#L24-L34), [`quest.toml`](/quest.toml#L156-L202)) whenever AnTT, compiler, logic, and image hashes match a verified cached entry.
  - On a compiler, AnTT, or logic cache miss (when a candidate edits `rattle/compiler/`, `rattle/library/`, `rattle/logic/`, or `antt/`), run bounded `./bootstrap.sh build/rattle` using PR `#62`'s memory bounds ([`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md)) inside PR `#101`'s canonical NixOS FHS shell ([`/quest/m1/nixos-fhs-dev-shell.md`](/quest/m1/nixos-fhs-dev-shell.md)) and publish the verified cache entry.
  - Run `quest test --tier gate` on the candidate tree; never bypass `[tests.rattle-proofs]` stamp verification in [`quest.toml`](/quest.toml#L151-L226).
- **Coordinate `.githooks/pre-push` removal with [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005):**
  - Keep [`.githooks/pre-push`](/.githooks/pre-push) intact in this PR until [`kixel-ai/dotfiles#2005`](https://github.com/kixel-ai/dotfiles/issues/2005) enrolls `kixel-ai/rattle` (`quest-land.toml`, `ci-public-workflows.nix` `public.kixel-ai` allowlist, `py/dotfiles/cli/repo_settings.py` `PINNED_GROUPS`, `nixos/modules/quest-land.nix` elevated `timeout` >= 150–180 min + small `batchSize`), runs `repo-settings apply`, and passes a live canary; then remove `.githooks/pre-push` in the enrollment follow-up to clear `hook_drift`.
- **Verification & review gate:**
  - Make zero edits to `rattle/compiler/`, `rattle/library/`, or `rattle/logic/`.
  - Validate workflow YAML syntax, strict `if:` guard, pinned action SHAs (no floating tags), read-only permissions, absence of `concurrency:`, and both `RATTLE_COMPILER_CACHE` hit and cache-miss bounded bootstrap paths on `azure-x64`.
  - Note: this PR touches self-hosted workflow trust boundaries (requires `ask_human` on merge).

## Required

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - bounds Bazel/Cargo build memory on shared `azure-x64` `kx-public` slots (PR `#62`)
- [Provide a canonical Nix flake and Linux FHS dev environment](/quest/m1/nixos-fhs-dev-shell.md) - supplies the NixOS FHS build/proof environment on `azure-x64` (PR `#101`)

## Closes

- [#122](https://github.com/kixel-ai/rattle/issues/122)

## Related

- [kixel-ai/dotfiles#2005](https://github.com/kixel-ai/dotfiles/issues/2005) - cross-repo `quest-land.toml`, `ci-public-workflows.nix` (`public.kixel-ai` allowlist), `py/dotfiles/cli/repo_settings.py` (`PINNED_GROUPS`), `nixos/modules/quest-land.nix` (`timeout` >= 150–180 min + small `batchSize`), and live canary enrollment

## Hosts

- linux
- x86_64 - validates workflow runner targeting, `RATTLE_COMPILER_CACHE` seeding, and bounded bootstrap on `azure-x64`
