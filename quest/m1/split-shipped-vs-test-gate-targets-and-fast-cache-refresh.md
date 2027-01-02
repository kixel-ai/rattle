# [S] Split shipped vs test gate targets and reuse cached PGO image on main cache refresh

## Goal

Cut merge-queue (`Queue / Check`) and `Nightly / Refresh compiler cache` CPU burn by **~400–700+ CPU-h/week** without dropping coverage of shipped code or transitive test dependencies: (1) split `//compiler:proved` (307 targets: 208 shipped + 99 `/tests`) and `//compiler:verdicts` (20 targets: 5 shipped + 15 test/fuzz `.proved` binaries, adding `verdict_test` wrappers for the 14 that currently lack one) so non-prover/non-library/non-logic `tier = gate` batches prove 100% of shipped code plus the exact reverse-dependency (`rdeps`) closure of touched packages (while `touched_core_prover_or_logic == 1` or any `library/` batch still proves the full union, and `tier = nightly` / `release-gate` always proves everything), (2) update the matching `tier = gate` target description in [`AGENTS.md`](/AGENTS.md), and (3) let `push`-triggered `Nightly / Refresh compiler cache` (`cache-only` mode) pass `--reuse-image-cache` when `antt/` and `bootstrap/image/` are unchanged (cutting 51m refresh runs to ~10–14m while keeping scheduled daily `Nightly 5-stage & proofs` strictly no-cache from source).

Non-goals: skipping proofs of any shipped `//library/*`, `//logic/*`, shipped `//compiler/*` crate, or shipped binary (`bootstrap`, `rattle`, `verified`, `rattle_format`, `stack-depth`) in `tier = gate`, skipping `//compiler:proved` / `//compiler:verdicts` when `touched_core_prover_or_logic == 1` or `touched_library` is non-empty, overriding [`/quest/m1/close-quest-toml-gates-and-kernel-assertions.md`](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md), weakening `tier = nightly` or `release-gate` (which always prove all 307 `//compiler:proved` + all 20 `//compiler:verdicts` + `//compiler:runs` with a clean from-source PGO `image`), or duplicating [`/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md`](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) (PR `#201`).

## Plan

Decided 2027-01-01 (Maintainer, `/quest-plan` CPU-first dev-cycle audit): ✅ split `//compiler:proved` and `//compiler:verdicts` into shipped vs test suites with `verdict_test` targets and `rdeps`-based test selection for pure non-prover/non-library/non-logic `tier = gate` batches (keeping full `//compiler:proved` + `//compiler:verdicts` whenever `touched_core_prover_or_logic == 1` or `touched_library` is non-empty), update [`AGENTS.md`](/AGENTS.md) to match, and pass `--reuse-image-cache` on `push`-triggered `Refresh compiler cache` runs in [`.github/workflows/nightly.yml`](/.github/workflows/nightly.yml) (keeping scheduled daily `Nightly 5-stage & proofs` strictly no-cache from source; rejected: keeping full `//compiler:proved` + `//compiler:verdicts` on every non-prover batch; skipping reverse-dependent tests on `typeck`/`types`/logic/library edits; skipping shipped compiler proofs in `tier = gate`; leaving `AGENTS.md` out of sync with `scripts/rattle-proofs.sh`).

- **Split `//compiler:proved` and `//compiler:verdicts` and add missing `verdict_test` targets ([`rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel)):**
  - Split `//compiler:proved` (307 targets today) into:
    - `//compiler:proved_shipped`: all 208 non-test shipped compiler, tool, and lemma proof targets (`//compiler/...` excluding `/tests`, plus `//tools/...` and `:lemmas_test`).
    - `//compiler:proved_tests`: the 99 `/tests` proof targets under `//compiler/...`.
    - Keep `//compiler:proved` as a `test_suite` combining `proved_shipped` + `proved_tests` so existing callers and `tier = nightly` remain unchanged.
  - Add a `verdict_test` target for each of the 14 `.proved` test/fuzz binaries in `//compiler:verdicts` ([`rattle/compiler/BUILD.bazel:820-844`](/rattle/compiler/BUILD.bazel#L820-L844)) that currently lack one (matching `//compiler/cli/sparse/tests/whole_file:whole_file_verdict_test` / `verdict_test`), and split `//compiler:verdicts` (20 targets today) into:
    - `//compiler:shipped_verdicts`: the 5 shipped binaries (`//compiler/cli/bootstrap:bootstrap`, `//compiler/cli/rattle:rattle`, `//compiler/cli/verified:verified`, `//tools/format/cli:rattle_format.proved`, `//tools/stack-depth:stack_depth.proved`).
    - `//compiler:test_verdicts` (filegroup of the 15 test/fuzz `.proved` binaries) and `//compiler:test_verdicts_tests` (`test_suite` of their 15 `verdict_test` targets).
    - Keep `//compiler:verdicts` as a `filegroup` combining `shipped_verdicts` + `test_verdicts` so existing callers and `tier = nightly` remain unchanged.
  - Add a build-graph check confirming `//compiler:proved` == `proved_shipped` ∪ `proved_tests`, `//compiler:verdicts` == `shipped_verdicts` ∪ `test_verdicts`, and no `/tests` target leaks into `proved_shipped`.
- **Select `tier = gate` test targets by reverse dependencies (`rdeps`) and keep full suite on prover/logic/library changes ([`scripts/rattle-proofs.sh:532-555`](/scripts/rattle-proofs.sh#L532-L555)):**
  - In `tier = gate`:
    - When `touched_core_prover_or_logic == 1`, `touched_bootstrap == 1`, `${#touched_library[@]} > 0`, or `have_diff == 0`: prove the **full** union (`//library/*`, `//compiler:proved`, `//compiler:verdicts`, CLI/tool tests, and any `touched_tests`) so prover, typeck, borrowck, backend, logic, AnTT, and stdlib batches never miss a downstream test crate or `.proved` verdict.
    - When `touched_core_prover_or_logic == 0 && touched_bootstrap == 0 && ${#touched_library[@]} == 0` (pure non-prover compiler crates such as `syntax`, `resolve`, `driver`, `cli`, `pool`, `engine`, `known`, `limits`, `base`, or `tools/`/`tests/`): prove all 9 `//library/*` crates, `//compiler:proved_shipped`, `//compiler:shipped_verdicts`, CLI/tool tests, PLUS the exact transitive reverse-dependency test closure computed via:
      - `bazel query "kind('.*_test', rdeps(//compiler:proved_tests + //compiler:test_verdicts_tests, <touched_pkgs_expr>))"`
      - plus the existing PR-tier direct package query (reusing [`scripts/rattle-proofs.sh:584-592`](/scripts/rattle-proofs.sh#L584-L592)'s `except set(//compiler/typeck/tests:cases_test //compiler/elaborate/tests:cases_test)` exclusion until [`/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md`](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md) lands) and any `verdict_test` targets inside `touched_compiler_pkgs` and `touched_tests` (ensuring editing `rattle/tests/random/src` or `rattle/compiler/driver/tests/random_edits/src` always proves `random_program.proved` / `random_edits.proved`!).
  - In `tier = nightly` (and `release-gate`): continue proving all 9 `//library/*` + `//compiler:proved` (307) + `//compiler:verdicts` (20) + `//compiler:runs` + CLI/tool tests.
- **Update [`AGENTS.md`](/AGENTS.md) to stay accurate (maintainer-approved required step):**
  - Update the `Merge-queue batch gate` bullet in [`AGENTS.md`](/AGENTS.md) to state that `tier = gate` proves every `//library/*` crate, shipped compiler/verdict targets, and all reverse-dependent tests (and full `//compiler:proved` + `//compiler:verdicts` whenever core prover, logic, AnTT, or stdlib files change), while `tier = nightly` proves the full test-verdict suite unconditionally.
- **Speed up `push`-triggered `Nightly / Refresh compiler cache` ([`.github/workflows/nightly.yml:68-96`](/.github/workflows/nightly.yml#L68-L96)):**
  - In the `github.event_name == 'push' || inputs.mode == 'cache-only'` step (trusted `main`-only `public-async` runner), pass `--reuse-image-cache` to `rattle/bootstrap.sh "$seed"`, so `main` pushes that did not modify `antt/` or `bootstrap/image/` skip the ~22.5-minute fat-LTO PGO `image` rebuild and finish the verified 5-stage `stage4 == stage5` publish in ~10–14 minutes (~75% less CPU and 4× shorter seed-staleness window for `Queue / Check`).
  - Keep scheduled daily `Nightly 5-stage & proofs` (`tier = nightly`) and manual `mode = full` strictly **no-cache** (never passing `--reuse-image-cache`), so daily `main` and pre-release runs always rebuild the fat-LTO PGO `image` cleanly from source and refresh `RATTLE_COMPILER_CACHE/image/`.
- **Verification:**
  - Benchmark cold `tier = gate` CPU-seconds and wall time on a non-prover compiler batch (e.g. `compiler/driver` or `tools/format`) before vs after splitting `proved_shipped` + `shipped_verdicts` + `rdeps`.
  - Verify `bazel query` confirms exact partition equality for `//compiler:proved` and `//compiler:verdicts` and that all 15 `test_verdicts` have working `verdict_test` targets.
  - Test `scripts/rattle-proofs.sh gate` target selection on: (a) a `compiler/typeck` edit (`touched_core_prover_or_logic=1` → full `//compiler:proved` + `//compiler:verdicts`), (b) a `compiler/driver` edit (selects `proved_shipped`, `shipped_verdicts`, and `rdeps` including `random_edits` / `reruns` `verdict_test`), (c) a `tests/random` edit (selects `random_program` `verdict_test`), and (d) `tier = nightly` (selects full union + `//compiler:runs`).
  - Verify `nightly.yml` passes `--reuse-image-cache` ONLY on `push`/`cache-only` and never on scheduled/full runs.

## Required

- [Speed up merge-queue gate with 1-stage O3 + cached PGO image, fix seed deadlock, and parallelize bootstrap-static](/quest/m1/fix-merge-queue-o3-gate-and-seed-deadlock.md) - introduces `--reuse-image-cache` on `rattle/bootstrap.sh` in PR `#201`

## Related

- [Fix bootstrap/cache races, fail-open image-hash checks, nightly shallow clone, and macOS export portability](/quest/m1/harden-bootstrap-cache-races-and-nightly.md) - sibling `.github/workflows/nightly.yml` quest
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - sibling `full_gate_targets` quest

## Hosts

- linux
- x86_64 - verifies `//compiler:proved_shipped`, `//compiler:shipped_verdicts`, `verdict_test` wrappers, `rdeps` `gate` selection, and CPU benchmark
