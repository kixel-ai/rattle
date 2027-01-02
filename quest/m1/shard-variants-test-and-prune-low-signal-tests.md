# [S] Shard 29-minute variants_test, reuse Bazel stdlib, and prune low-signal tests

## Goal

Cut `//tests/programs:variants_test` from **26–29 minutes (`1,579.6s` in run `53260632774`; `1,751.9s` in run `53299776309`)** down to **~20–45 seconds per touched program** (and fully parallelized across cores in `nightly` / `release-gate`), and eliminate low-signal/redundant proof compute: (1) refactor [`rattle/tests/programs/variants.sh`](/rattle/tests/programs/variants.sh) and [`rattle/tests/programs/BUILD.bazel`](/rattle/tests/programs/BUILD.bazel) to consume Bazel's already-proved `//library/{core,os,access,heap,global,alloc,std}` outputs instead of re-proving the entire stdlib from scratch inside bash, and shard all 46 `check_<program>` suites into independent per-program Bazel test targets (`variants_<program>_test`), (2) audit and delete pure duplicate/low-signal variant cases and redundant tests without losing any distinct failure-mode coverage, and (3) exclude `codegen/quick` + `passes/quick-specialize` (29/307 `//compiler:proved` crates = 9.4%, 17/68 `//compiler:runs` targets = 25%, already slated for deletion) from `tier = gate` unless `quick` files themselves are touched.

Non-goals: deleting `codegen/quick` or `passes/quick-specialize` outright (owned by [`/quest/m1/spike-retire-quick-backend.md`](/quest/m1/spike-retire-quick-backend.md) and [`/quest/m2/retire-quick-backend.md`](/quest/m2/retire-quick-backend.md)), dropping distinct negative/soundness refusal checks from `variants.sh` (only pure duplicates already tested identically elsewhere are removed), or replacing [`/quest/m1/ten-minute-main-merge-gate.md`](/quest/m1/ten-minute-main-merge-gate.md)'s `scripts/rattle-proofs.sh` tiering.

## Plan

Decided 2027-01-02 (Maintainer, `/quest-plan` vision update `kixel-ai/quest#3220`): ✅ shard monolithic 29-minute `//tests/programs:variants_test` into per-program Bazel test targets reusing Bazel's proved stdlib, delete verified duplicate/low-signal variant cases, and exclude doomed `codegen/quick` + `passes/quick-specialize` targets from `tier = gate` unless `quick` files themselves are touched (rejected: keeping `variants_test` as a single 29m serial shell script that re-proves all of `core..std` from scratch; deleting negative soundness refusal checks without proving duplicate coverage).

- **Reuse Bazel's proved stdlib and shard `variants_test` into 46 per-program Bazel targets ([`rattle/tests/programs/variants.sh`](/rattle/tests/programs/variants.sh), [`rattle/tests/programs/BUILD.bazel`](/rattle/tests/programs/BUILD.bazel), [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh)):**
  - Today [`rattle/tests/programs/variants.sh:1166-1197`](/rattle/tests/programs/variants.sh#L1166-L1197):
    1. Runs `step logic core` and `for crate in $(below std) std; do build_crate $crate; done` inside the test sandbox — re-proving the entire standard library from scratch with zero Bazel cache reuse (~8–10 minutes wasted before testing a single variant!).
    2. Loops over 46 `programs` capped at `jobs >= 4` inside one `logic_test(name = "variants_test", size = "large")` action — so touching any 1 file under `rattle/tests/programs/` (e.g., `erased_writer/variants.sh` in PR `#219`) runs all 46 suites serially for **26–29 minutes**!
  - Fix both root causes cleanly:
    1. Add a shared Bazel rule/helper (or `data` dependency on Bazel's proved unsliced/standard `//library/{core,os,access,heap,global,alloc,std}` artifacts and `//bazel:checked_logic`) so each variant test copies pre-proved stdlib artifacts into its work dir instead of running `build_crate` on `core..std` from scratch (keep the single `mapping_uses`/`thread_uses`/`#[system_call]` stdlib check at `variants.sh:1170-1180` as its own tiny `<5s` `variants_stdlib_invariants_test` target!).
    2. Generate one `logic_test(name = "variants_%s_test" % prog, ...)` per program in `rattle/tests/programs/BUILD.bazel` (setting `VARIANTS = prog` and narrowing each target's `data` to ONLY the program + its single `depends_on` crate + stdlib artifacts, instead of all 183 `//tests/programs/*` packages!), and keep `test_suite(name = "variants_test", tests = [...])` for `nightly` / `release-gate`.
    3. Update [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh)'s `rattle/tests/programs/*` package selector so touching `rattle/tests/programs/<prog>/**` selects ONLY `//tests/programs/<prog>/...` + `//tests/programs:variants_<prog>_test` (never the entire `variants_test` 46-suite umbrella!) in `tier = pr` and `tier = gate`.
- **Audit and prune duplicate / low-signal tests and variants (`rattle/tests/`, `rattle/compiler/BUILD.bazel`):**
  - Profile all 46 `variants_<prog>_test` targets after sharding and audit [`rattle/tests/programs/variants.sh`](/rattle/tests/programs/variants.sh) and [`rattle/tests/programs/library_variants.sh`](/rattle/tests/programs/library_variants.sh) for:
    - Cases that duplicate an identical refusal/proof check already covered by `//tests/errors/...`, `//tests/prover/...`, `//tests/unproved/...`, or `//tests/library/...` (delete verified duplicates, documenting each removal with the covering test target in the PR description).
    - Redundant `//compiler:verdicts` test/fuzz targets or slow `//tests/` rules that burn >30s without unique signal (e.g., verify whether any `tests/programs` variant re-checks unchanged unmodified baselines already proved by its own `BUILD.bazel` `rattle_binary` / `program_test` target).
  - Verify every remaining negative refusal check (`fails ...`) still fails for its exact expected diagnostic after pruning.
- **Exclude `codegen/quick` + `passes/quick-specialize` from `tier = gate` until retired ([`rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel), [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh)):**
  - Today `codegen/quick` and `passes/quick-specialize` account for **29/307 (9.4%)** of `//compiler:proved` and **17/68 (25%)** of `//compiler:runs` while being explicitly slated for deletion in [`VISION.md`](/VISION.md).
  - Tag or partition `quick` targets out of `//compiler:proved_shipped` (keeping them in `//compiler:proved` and `//compiler:runs` for `nightly` / `release-gate` until [`/quest/m2/retire-quick-backend.md`](/quest/m2/retire-quick-backend.md) deletes them), so `tier = gate` only proves/runs `quick` targets when files under `rattle/compiler/backend/codegen/quick/**` or `rattle/compiler/backend/passes/quick-specialize/**` are directly edited.
- **Verification:**
  - Benchmark before vs after on `x86_64-linux`: (a) single-program `bazel test //tests/programs:variants_erased_test` (confirm drop from `1,751.9s` to `<60s`), (b) full parallel `bazel test //tests/programs:variants_test` across all 46 sharded targets (confirm wall time drops drastically via full-core parallelism + Bazel stdlib reuse), and (c) confirm every retained negative refusal case in `variants_test` passes.
  - Verify `scripts/rattle-proofs.sh pr` and `gate` on a 1-file edit under `rattle/tests/programs/erased_writer/` selects only `//tests/programs/erased_writer/...` + `//tests/programs:variants_erased_test` (not all 46 suites), and on a non-`quick` compiler edit selects zero `quick` targets.
  - Run `quest test --tier pr` on `x86_64-linux`.

## Related

- [Switch tier = gate to affected-only proofs, dual compiler checks, and fail-fast --nokeep_going](/quest/m1/ten-minute-main-merge-gate.md) - coordinates `scripts/rattle-proofs.sh` target selection
- [Stand up async release-gate and stable promotion for full proofs, 5-stage bootstrap, and AnTT sweeps](/quest/m1/async-release-gate-and-stable-promotion.md) - runs the full 46-target `//tests/programs:variants_test` suite asynchronously
- [Spike retiring codegen/quick and passes/quick-specialize](/quest/m1/spike-retire-quick-backend.md) - measures and unblocks deleting `codegen/quick` + `passes/quick-specialize` completely
- [Retire codegen/quick and passes/quick-specialize (~610k lines)](/quest/m2/retire-quick-backend.md) - permanently deletes all 29 quick proof crates and 17 quick test runs

## Hosts

- linux
- x86_64 - benchmarks sharded `variants_*_test` targets, verifies Bazel stdlib artifact reuse, and runs `quest test --tier pr`
