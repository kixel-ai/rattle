# [S] Bisect and revert red nightlies automatically

## Goal

Make a red scheduled `Nightly` on `main` alert, name the culprit merge, and open its revert PR without anyone investigating, so slow checks can leave synchronous `main` merges safely. Today `nightly.yml` only fails; the queue's automatic bisection covers candidates before they merge, not regressions found afterwards.

Non-goals: `release-gate` and `stable` promotion (owned by [`/quest/m1/async-release-gate-and-stable-promotion.md`](/quest/m1/async-release-gate-and-stable-promotion.md)), moving any check between tiers, or landing a revert without the normal queue.

## Plan

Decided 2027-01-02 (Agent, review of PR [`#280`](https://github.com/kixel-ai/rattle/pull/280)): ✅ adopt `kixel-ai/quest`'s shared workflows in their own quest, which needs no `stable` branch, and make it `Required` by every quest that takes a check off `main` merges (rejected: an alert alone, which leaves `main` broken until someone looks; folding this into the release-gate quest, which waits on `stable` rulesets; a Rattle-only bisect script).

- **Record verdicts per suite:** report each `quest.toml` suite's result from the scheduled run, with the last `main` SHA at which that suite passed, so a red suite has a good and a bad endpoint. Add the macOS suites to the same schedule.
- **Alert:** add the `ci-alert.yml` caller that `kixel-ai/quest/docs/github-actions.md` documents, for `Nightly` on `main`.
- **Bisect and revert:** for each red suite, call `kixel-ai/quest/.github/workflows/bisect.yml` with its name, endpoints, runner and red quest path. It reproduces the failure first and reports a flake instead of blaming a merge, then opens the revert PR.
  - Run it on the read-only `public` slots with `RATTLE_BAZEL_REMOTE_UPLOAD=0`, since only `nightly.yml` may publish to the shared caches.
  - The shared job stops after 90 minutes, less than two full `rattle-proofs` runs. Narrow each step to the Bazel targets that failed, reusing the published compiler of each step's commit. If a 5-stage or fat-LTO failure still cannot fit, file a `kixel-ai/quest` issue for a timeout input and wait for it here rather than dropping that suite.
- **Verification:**
  - On a protected scratch branch, plant a contract error a few merges back that only a full sweep catches. Confirm that the alert arrives, the bisect names that merge, and the revert PR opens.
  - Confirm that a failure which does not reproduce reports a flake and reverts nothing.
  - Time a bisect of `rattle-proofs` and of the 5-stage bootstrap over 8 merges.

## Related

- [Stand up async release-gate and stable promotion for full proofs, 5-stage bootstrap, and AnTT sweeps](/quest/m1/async-release-gate-and-stable-promotion.md) - promotes only green nightlies
- [Switch tier = gate to affected-only proofs, dual compiler checks, and fail-fast --nokeep_going](/quest/m1/ten-minute-main-merge-gate.md) - moves the full proof sweep off `main` merges

## Hosts

- linux
- x86_64 - runs the planted-regression bisect and its timing
