# [M] Stand up async release-gate and stable promotion for full proofs, 5-stage bootstrap, and AnTT sweeps

## Goal

Stand up `kixel-ai/rattle`'s async `release-gate` + `stable` branch promotion pipeline (matching `kixel-ai/quest`'s shared `promote.yml` / `release-gate` contract) so that **every expensive repo-wide verification step runs asynchronously off `main` and blocks `stable` promotion and releases**, allowing `main` merges (`Queue / Check`) to stay at our ≤10-minute goal with zero loss of shipped assurance: (1) add `.github/workflows/release-checks.yml` reporting `release-gate` (triggered on `quest-queue/stable/candidate`, `workflow_call`, and `workflow_dispatch`), (2) run the complete heavy suite asynchronously (`clean from-source 5-stage stage4 == stage5 bootstrap`, full `//library/*` + `//compiler:{proved,verdicts,runs}` + the whole `//tests/...` tree + `//bootstrap/image:{memory_test,allocator_test}`, fat-LTO `bootstrap-static` on Linux and macOS, the full `antt/devloop.sh`, and `reference-proofs-full`), (3) reconcile scheduled `nightly.yml` with `kixel-ai/quest/.github/workflows/promote.yml` so clean nightly `main` runs open/refresh `main → stable` Promotion PRs automatically while red runs never promote, and (4) configure `[repo] stable = "stable"` in [`quest.toml`](/quest.toml) and wire [`/quest/m3/standalone-rattle-releases.md`](/quest/m3/standalone-rattle-releases.md) to publish exclusively from `release-gate`-verified `stable` commits.

Non-goals: publishing standalone binaries or crates (owned by [`/quest/m3/standalone-rattle-releases.md`](/quest/m3/standalone-rattle-releases.md)), changing `tier = gate` (`Queue / Check`) affected-only selection (owned by [`/quest/m1/ten-minute-main-merge-gate.md`](/quest/m1/ten-minute-main-merge-gate.md)), or warming `main` Bazel remote cache on `push` (owned by [`/quest/m1/warm-main-bazel-remote-cache-and-fix-antt-src-hits.md`](/quest/m1/warm-main-bazel-remote-cache-and-fix-antt-src-hits.md)).

## Plan

Decided 2027-01-02 (Maintainer, `/quest-plan` vision update `kixel-ai/quest#3220`): ✅ stand up `release-checks.yml` (`release-gate`) + `stable` promotion on `kixel-ai/rattle` so all slow repo-wide proofs, 5-stage `stage4 == stage5` determinism, fat-LTO static links, and full AnTT devloop/oracles/recursion-audit/reference sweeps run asynchronously and block `stable` and releases rather than blocking `main` merges (rejected: keeping `rattle` without `stable`/`release-gate` and forcing every heavy check into synchronous `Queue / Check`).

- **Configure `stable` and `nightly`/`release-gate` tiers in [`quest.toml`](/quest.toml) and [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh):**
  - Declare `stable = "stable"` under `[repo]` in [`quest.toml`](/quest.toml).
  - Ensure `quest test --tier release-gate --all` (and `quest test --tier nightly --all`) executes every expensive repo-wide suite with zero skipped checks:
    - `[tests.rattle-proofs]` (`tier = nightly` / `release-gate`): clean from-source 5-stage `stage4 == stage5` O3 PGO bootstrap (never passing `--reuse-image-cache`), full `//library/*`, `//compiler:proved` (307), `//compiler:verdicts` (20), `//compiler:runs` (68), the whole `//tests/...` tree (minus the explicit exclusion list in `full_nightly_targets`), `//bootstrap/image:{memory_test,allocator_test}`, CLI/tool tests, with `--keep_going` so a single failure still reports every broken target.
    - `[tests.bootstrap-static]` (full fat-LTO on Linux X64 and macOS `aarch64-darwin`).
    - `[tests.antt-devloop]` (`FMT_CHECK=1 antt/devloop.sh`, without `--landing`): it alone covers the `LANDING_SKIP` oracles, the skipped single tests, the second reading, both elaborator audit builds, the three judge builds, the kernel steps and the recursion audit, so no separate oracle or audit task runs beside it.
    - `[tests.reference-proofs-full]` (full Stage-0 reference + backend proofs with `--no-cache` / empty `ANTT_CACHE_DIR`).
    - Optional periodic `recheck` (`KERNEL=both`) integration once [`/quest/m2/frontend-backend-differential-oracles-and-recheck.md`](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) lands.
- **Add `.github/workflows/release-checks.yml` (`release-gate`) and wire promotion in [`.github/workflows/nightly.yml`](/.github/workflows/nightly.yml):**
  - Create `.github/workflows/release-checks.yml` triggered on `push` to `quest-queue/stable/candidate`, `workflow_call` (with `ref` input), and `workflow_dispatch` (for an existing commit on `main` or `stable`), running the Linux `azure-x64` (`public-async`) full verification job and the macOS `bootstrap-static` verification job in parallel, ending in one required `release-gate` summary job that fails closed unless every leg succeeded.
  - Run it on the trusted `public-async` slots with the same read-write caches as `nightly.yml`: what it checks has already landed on `main` (Maintainer, 2027-01-02; rejected: read-only `public` slots). Refuse a `ref` input that is not on `main` or `stable`. A `main → stable` promotion passes this by definition. For a candidate push, a first job on a GitHub-hosted runner checks, without running candidate code, that every non-merge commit is already on `main` or `stable` and that each merge commit's tree is what `git merge-tree` gives for its parents. A `stable` hotfix that has not landed yet fails that check and runs on the read-only `public` slots instead, set up like [`queue-build.yml`](/.github/workflows/queue-build.yml).
  - Update [`.github/workflows/nightly.yml`](/.github/workflows/nightly.yml):
    - Keep `push` on `main` strictly as the fast async cache-refresh & Bazel remote-cache warm job (owned/tuned by [`/quest/m1/warm-main-bazel-remote-cache-and-fix-antt-src-hits.md`](/quest/m1/warm-main-bazel-remote-cache-and-fix-antt-src-hits.md)).
    - Have the daily scheduled `Nightly` run invoke `release-checks.yml` (publishing the clean from-source 5-stage compiler + PGO `image` + Bazel remote cache on `main`) and, when every gating suite passes, call `kixel-ai/quest/.github/workflows/promote.yml` to open/update the `main → stable` Promotion PR. A red run never promotes; [`/quest/m1/bisect-and-revert-red-nightlies.md`](/quest/m1/bisect-and-revert-red-nightlies.md) alerts, bisects and reverts.
  - Add `.github/workflows/back-sync.yml` (or mirror `kixel-ai/quest`'s `back-sync.yml`) if `stable` ever receives hotfixes/release commits that must merge back to `main`.
- **Update docs and release dependency:**
  - Document the `main` (≤10m affected-only) → `nightly` / `release-gate` (async full-repo + 5-stage) → `stable` promotion lifecycle in [`AGENTS.md`](/AGENTS.md) and link [`/quest/m3/standalone-rattle-releases.md`](/quest/m3/standalone-rattle-releases.md) to require a passing `release-gate` on `stable`.
- **Verification:**
  - Validate workflow YAML syntax and pinned action SHAs (`actionlint` / `quest check`).
  - Run `quest test --json --tier release-gate --all` and `quest test --json --tier nightly --all` on Linux X64 and macOS `aarch64-darwin` confirming every heavy suite is selected and passes end-to-end.
  - Dispatch `release-checks.yml` manually via `workflow_dispatch` on a `main` commit and verify `release-gate` reports green after running clean 5-stage bootstrap + full proofs + fat-LTO `bootstrap-static` + AnTT + reference checks, verify a simulated failure in any leg fails `release-gate` closed, verify a `ref` that is on neither `main` nor `stable` is refused, and verify a promotion candidate runs on `public-async` while a hotfix candidate, or a merge commit with an extra edit, runs on `public` and cannot write either shared cache.

## Waiting

- kixel-ai/dotfiles: create the `stable` branch, `stable` + `quest-queue/stable/candidate` rulesets (requiring `release-gate` once live), `promotion` GitHub environment with `PROMOTION_TOKEN`, and admit `release-checks.yml` in the `public-async` and `public` runner groups for `main`, `stable` and `quest-queue/stable/candidate` (verify via `gh api repos/kixel-ai/rattle/branches/stable` and `gh api repos/kixel-ai/rattle/rulesets`)

## Related

- [Bisect and revert red nightlies automatically](/quest/m1/bisect-and-revert-red-nightlies.md) - handles a red nightly; this quest handles promotion
- [Switch tier = gate to affected-only proofs, dual compiler checks, and fail-fast --nokeep_going](/quest/m1/ten-minute-main-merge-gate.md) - moves heavy suites out of synchronous `Queue / Check` into `nightly` / `release-gate`
- [Warm Bazel remote cache on main pushes and fix @antt_src cache misses](/quest/m1/warm-main-bazel-remote-cache-and-fix-antt-src-hits.md) - keeps `nightly.yml` `push` fast for `main` cache warming while scheduled/release runs stay strictly clean from source
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - wires the full `antt/devloop.sh`, `//compiler:runs`, and `//tests/...` into `nightly` / `release-gate`
- [Narrow 5-stage bootstrap triggers and defer 5-stage verification to nightly and release-gate](/quest/m1/narrow-bootstrap-triggers-and-defer-5stage-pr-to-gate.md) - defers 5-stage `stage4 == stage5` determinism into `nightly` / `release-gate`
- [Tier quest.toml Rust/AnTT tasks for 10m main merges and unify prebuilt antt and Cargo caches](/quest/m1/tier-quest-toml-and-unify-antt-cargo-caches.md) - moves fat-LTO `bootstrap-static`, `antt-recursion-audit`, and broad `reference-proofs` into `nightly` / `release-gate`
- [Publish standalone pre-compiled rattle + stdlib GitHub Releases](/quest/m3/standalone-rattle-releases.md) - publishes releases exclusively from `release-gate`-verified `stable` commits

## Hosts

- linux
- x86_64 - verifies `quest test --tier release-gate --all` and `release-checks.yml` on `azure-x64`
- macos - verifies macOS `bootstrap-static` leg of `release-checks.yml`
