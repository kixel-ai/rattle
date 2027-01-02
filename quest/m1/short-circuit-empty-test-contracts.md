# [S] Short-circuit empty NAME.tests contracts step in rattle CLI

## Goal

Eliminate the wasted AnTT `contracts` elaboration that [PR `#131`](https://github.com/kixel-ai/rattle/pull/131) introduced for `NAME.tests` targets on crates with no tests: make `rattle contracts --tests` check once for test code and `ForTests.antt` specs and emit typed `no_tests` sentinels without invoking AnTT, have `rattle theorem --tests` recognize that sentinel instead of running `testing::has_test_code` a second time, ensure all non-`theorem` readers reject the sentinel fail-closed, and measure the before/after proving wall time and memory savings.

Non-goals: adding a manual `has_tests = True` attribute or split Bazel rule in `rattle/bazel/rules.bzl` (forgetting it silently skips test proofs), reverting PR `#131`'s `typing` check for `NAME.tests`, or modifying `rattle/logic/`.

## Plan

Decided 2027-01-02 (orchestrator, `/quest-plan` 2027-01-02 audit): ✅ short-circuit `rattle contracts --tests` inside `rattle/compiler/cli/rattle/src/proofs.rt` once and reuse its typed sentinel in `theorem --tests`, rather than duplicating `has_test_code` across both steps or adding error-prone `BUILD.bazel` flags (rejected: `has_tests = True` in `BUILD.bazel`, which fails open when omitted; a split Bazel rule, since Starlark cannot inspect `.rt` sources for `#[test]`/`#[cfg(test)]` at load time; restoring the pre-`#131` `is_shared = False` rule, which proves tested crates twice).

- **Root cause (`#131`):**
  - PR `#131` changed `_prove` in [`rattle/bazel/rules.bzl:201`](/rattle/bazel/rules.bzl#L201) so `NAME.tests` always runs `is_shared = True` (`contracts` -> `theorem` -> `typing`) across all ~988 `rattle_library` targets.
  - While `theorem()` short-circuits when `!testing::has_test_code` ([`rattle/compiler/cli/rattle/src/proofs.rt:338`](/rattle/compiler/cli/rattle/src/proofs.rt#L338)), `contracts()` ([`proofs.rt:89-162`](/rattle/compiler/cli/rattle/src/proofs.rt#L89-L162)) runs full AnTT spec elaboration unconditionally — even on ~200+ compiler and library crates with zero tests.
  - Calling `testing::has_test_code` ([`rattle/compiler/cli/rattle/src/testing.rt:39-46`](/rattle/compiler/cli/rattle/src/testing.rt#L39-L46)) opens and checks two full compiler sessions (`Tests::Compared` and `Tests::Kept`), so running it in both `contracts` and `theorem` would penalize every crate that *does* have tests.
- **Make the test-presence decision once, in `contracts --tests` ([`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L80-L355)):**
  - **Preserve fail-closed startup checks:** both `contracts --tests` and `theorem --tests` MUST continue to run `start(arguments)` (validating `--logic-hashes` and `--checked-logic`, matching [`/quest/m2/fail-closed-rattle-cli-and-tracking.md`](/quest/m2/fail-closed-rattle-cli-and-tracking.md) / PR `#133`) **before** writing or accepting any `no_tests` sentinel, so mismatched logic hashes never exit 0 on test-free crates.
  - In `contracts()`, when `arguments.tests == Tests::Kept`: after `start(arguments)`, check whether `!has_for_tests_spec(&arguments.antt_files)` AND `!crate::testing::has_test_code(arguments, pool)?`.
  - When both hold, skip AnTT contract elaboration and write distinct, headered `no_tests` sentinel payloads to all four outputs of `contracts` (`arguments.output` [`.contracts`], `beside::PASSED`, `beside::LAYOUTS`, `beside::RECORDS`) so `checked.bzl` and Bazel outputs remain well-formed and distinguishable from truncated or corrupt files.
  - In `theorem()`, when `arguments.tests == Tests::Kept`:
    - After `start(arguments)`, if own `--contracts` input holds the `contracts` `no_tests` sentinel and the sidecars available to the `theorem` Bazel action (`passed_on` / `.below` and `records`, per [`rattle/bazel/proofs.bzl:287`](/rattle/bazel/proofs.bzl#L287) — NOT `.layouts`, which is passed only to `typing`) hold their matching sentinels, immediately write `no_tests()` to `arguments.output` without calling `testing::has_test_code` a second time.
    - Keep the existing `testing::has_test_code` check in `theorem()` only as the fallback for direct CLI invocations that pass no own `--contracts` file.
  - Ensure every other reader of `.contracts` / `.passed` / `.layouts` / `.records` (ordinary non-`--tests` `contracts`/`theorem`/`typing`, dependent crates, and test harnesses) rejects any `no_tests` sentinel fail-closed with a clear error (and let `typing --tests` validate its `.layouts` input alongside `no_tests()`).
- **Benchmark & verification:**
  - **Before/after measurement:** measure wall time, CPU-seconds, and peak RSS of proving `//compiler:proved` (or a representative batch of testless compiler crates plus tested library crates) before and after this change and record the numbers in PR `## Validation`.
  - Add prover/CLI regression tests under `rattle/tests/prover/` verifying:
    1. A crate with zero `#[test]` / `#[cfg(test)]` and no `ForTests.antt` short-circuits `contracts --tests` -> `theorem --tests` -> `typing --tests` cleanly without invoking AnTT.
    2. A crate with no `#[test]` functions but a `ForTests.antt` spec file still runs full `contracts --tests` and catches an invalid `ForTests.antt` contract.
    3. Any dependent crate, non-`--tests` step, or harness handed a `no_tests` contracts/theorem sentinel fails closed.
  - **Bootstrap migration gate:** Because `rattle/compiler/cli/**` changes, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, document the sentinel behavior in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md) if seed-visible, and pass `quest test --tier gate`.

## Related

- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - open PR `#133` rewrites `rattle/compiler/cli/rattle/src/proofs.rt` and sidecar records; coordinate merge order cleanly
- [Harden //:development and library-only compiler stamp freshness checks](/quest/m1/harden-dev-and-library-only-compiler-stamps.md) - companion `m1` `compiler/cli` quest from the 2027-01-02 audit (merge queue can batch both to share one 5-stage bootstrap)

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage bootstrap, before/after proof timing measurement, and `quest test --tier gate`
