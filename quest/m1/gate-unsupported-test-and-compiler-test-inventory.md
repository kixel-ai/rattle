# [S] Gate unsupported_test and enforce fail-closed compiler test inventory

## Goal

Wire `//compiler/proving/proof-terms/tests/unsupported:unsupported_test` into the full `nightly` / `release-gate` suite and the affected-only `pr` and `gate` core-compiler/prover + subpackage selection in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh), bound `check.sh` parallelism for cgroup RAM safety, audit and assign every untiered `//compiler/...` test target to `gate`, `nightly`, or deletion (testing `cases_test` first and explicitly excluding only any target that still fails until [`/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md`](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md) lands), and add a fail-closed check preventing new orphan compiler tests — with zero compiler bootstrap rebuild and zero new axioms.

Non-goals: modifying AnTT kernel profiles or `antt-appendvec` assertions (owned by [`/quest/m1/close-quest-toml-gates-and-kernel-assertions.md`](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md)), fixing `crate_loader` `cfg` erasure for `cases_test` (owned by [`/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md`](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md)), duplicating PR `#263`'s `//tests/errors/...` / `//tests/ffi/images/...` / `flake.nix` gating, or running reverse-dependency closures across the full test suite on every frontend PR.

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#260`): ✅ plan as a standalone zero-bootstrap `[S]` `m1` quest wiring `unsupported_test`, auditing every untiered `//compiler/...` test target into `gate`/`nightly`/deletion, bounding `check.sh` parallelism, and adding a fail-closed orphan-test inventory check (rejected: inline fix wiring only `unsupported_test` without the compiler-test inventory audit or cgroup RSS verification; folding into `[M]` `close-quest-toml-gates-and-kernel-assertions.md` which modifies AnTT kernels and requires a 5-stage bootstrap; folding into reviewed PR `#263` which is scoped to `//tests/errors`, `//tests/ffi/images`, and `flake.nix`; PR-tier full `rdeps` closure on every `borrowck`/`typeck` edit).

- **1. Wire `unsupported_test` into `gate` and PR tier ([`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh#L121-L127), [`scripts/rattle-proofs.sh:534-592`](/scripts/rattle-proofs.sh#L534-L592)):**
  - [`//compiler/proving/proof-terms/tests/unsupported:unsupported_test`](/rattle/compiler/proving/proof-terms/tests/unsupported/BUILD.bazel#L1-L34) checks 290 `Limit:`/`Wrong:` annotations against [`rattle/compiler/proving/proof-terms/README.md`](/rattle/compiler/proving/proof-terms/README.md), including 11 `Wrong:` soundness guards that must never prove ([`bounds/src/freed.rt:33-81`](/rattle/compiler/proving/proof-terms/tests/unsupported/bounds/src/freed.rt#L33-L81), [`data/src/statics.rt`](/rattle/compiler/proving/proof-terms/tests/unsupported/data/src/statics.rt), [`dyns/src/making.rt`](/rattle/compiler/proving/proof-terms/tests/unsupported/dyns/src/making.rt), [`calls/src/allocators.rt`](/rattle/compiler/proving/proof-terms/tests/unsupported/calls/src/allocators.rt)), yet is currently absent from `full_gate_targets`, `//compiler:proved`, `//compiler:verdicts`, and `//compiler:runs`.
  - Add `//compiler/proving/proof-terms/tests/unsupported:unsupported_test` to the full async suite (`full_nightly_targets`, or `full_gate_targets` if landing ahead of [`/quest/m1/ten-minute-main-merge-gate.md`](/quest/m1/ten-minute-main-merge-gate.md)).
  - In affected-only selection (`tier = pr` and affected-only `tier = gate`, [`scripts/rattle-proofs.sh:584-592`](/scripts/rattle-proofs.sh#L584-L592)), include `//compiler/proving/proof-terms/tests/unsupported:unsupported_test` whenever `touched_core_prover_or_logic == 1` OR any changed file lies under `rattle/compiler/proving/proof-terms/tests/unsupported/**` — closing the subpackage gap where [`scripts/rattle-proofs.sh:121-127`](/scripts/rattle-proofs.sh#L121-L127) resolves `tests/unsupported/bounds/src/freed.rt` to `//compiler/proving/proof-terms/tests/unsupported/bounds` and misses the parent package's `unsupported_test`.
- **2. Bound `check.sh` parallelism for cgroup RAM safety ([`rattle/compiler/proving/proof-terms/tests/unsupported/check.sh`](/rattle/compiler/proving/proof-terms/tests/unsupported/check.sh#L1-L21)):**
  - Today `check.sh:13-17` spawns all 9 `.dev` crates simultaneously in the background. Bound concurrent jobs in `check.sh` (e.g., respecting `nproc` / cgroup CPU & memory limits with a small bounded worker pool matching `tags = ["cpu:8"]` in [`BUILD.bazel`](/rattle/compiler/proving/proof-terms/tests/unsupported/BUILD.bazel)) and verify peak RSS and wall time under `scripts/rattle-proofs.sh`'s cgroup budget without altering [`compare.awk`](/rattle/compiler/proving/proof-terms/tests/unsupported/compare.awk) verdict semantics.
- **3. Audit and assign every untiered `//compiler/...` test target:**
  - Audit all currently untiered `*_test` targets under `rattle/compiler/` (not included in [`rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel#L104-L492)'s `proved`/`verdicts`/`runs` or `full_gate_targets`):
    - `sh_test`: [`//compiler/backend/runtime/tests:linked_test`](/rattle/compiler/backend/runtime/tests/BUILD.bazel)
    - `errors_test`: [`//compiler/borrowck/tests:*_test`](/rattle/compiler/borrowck/tests/BUILD.bazel) (42), [`//compiler/traits/tests/errors:*_test`](/rattle/compiler/traits/tests/errors/BUILD.bazel) (11), [`//compiler/types/lang_items/tests:*_test`](/rattle/compiler/types/lang_items/tests/BUILD.bazel) (3)
    - `logic_test`: [`//compiler/backend/tests:{declared_test,steps_test}`](/rattle/compiler/backend/tests/BUILD.bazel), [`//compiler/proving/quote/tests:names_test`](/rattle/compiler/proving/quote/tests/BUILD.bazel), [`//compiler/proving/statements/tests/check:cases_test`](/rattle/compiler/proving/statements/tests/check/BUILD.bazel)
    - `program_test` (50): `//compiler/proving/proof-terms/tests/examples/...` (28), `//compiler/backend/abi/tables/tests/*` (9), [`//compiler/elaborate/tests/{arms,exits,order,unchosen,bare_test,cases_test}`](/rattle/compiler/elaborate/tests/BUILD.bazel) (6), [`//compiler/backend/tests/{dyn_methods,exposed,exposed.o3}`](/rattle/compiler/backend/tests/BUILD.bazel) (3), `//compiler/lower/tests/programs/{drops,tables}` (2), [`//compiler/typeck/tests/{addresses,cases_test}`](/rattle/compiler/typeck/tests/BUILD.bazel) (2)
    - `printing_test` targets across `//compiler/...`
  - Assign fast soundness/error/logic suites to affected-only `gate` (selected when their compiler packages change, plus unconditionally in `nightly` / `release-gate` via `//compiler:compiler_tests` in [`rattle/compiler/BUILD.bazel`](/rattle/compiler/BUILD.bazel)), heavy example/snapshot suites (`printing_test`, slow `program_test` suites) strictly to `nightly` / `release-gate`, and delete any genuinely dead or duplicate targets.
  - Run `//compiler/typeck/tests:cases_test`, `//compiler/elaborate/tests:cases_test`, and `//compiler/proving/statements/tests/check:cases_test` first (since `gap.rt:375` no longer has `#[cfg(test)]` on `main`): gate every `cases_test` target that currently passes, and record an explicit, documented exclusion ONLY for any `cases_test` target that still fails until [`/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md`](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md) lands.
- **4. Add a fail-closed orphan compiler-test inventory check:**
  - Add a fast mechanical check (in [`scripts/rattle-proofs.sh`](/scripts/rattle-proofs.sh), [`quest.toml`](/quest.toml), or a Bazel `sh_test` run in `gate` and `pr`) that queries every `*_test` under `//compiler/...` and fails loudly if any target is missing from `gate`, `nightly`, or the explicit documented exclusion list — preventing future orphan compiler tests.
- **5. Verification (zero bootstrap rebuild):**
  - Run `bazel test //compiler/proving/proof-terms/tests/unsupported:unsupported_test` directly and verify both the inventory check (including a negative check confirming an unassigned dummy `*_test` fails) and `quest test --tier pr` / `quest test --tier gate` using the cached `build/rattle` (no compiler or AnTT rebuild needed).

## Closes

- [#260](https://github.com/kixel-ai/rattle/issues/260)

## Related

- [Switch tier = gate to affected-only proofs, dual compiler checks, and fail-fast --nokeep_going](/quest/m1/ten-minute-main-merge-gate.md) - keeps `tier = gate` affected-only (≤10m goal) while running full test suites in `nightly` / `release-gate`
- [Run cfg erasure in crate_loader and gate compiler cases_test targets](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md) - owns fixing and gating the 2 known-broken `cases_test` targets excluded here
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - heavier `[M]` AnTT-kernel/bootstrap gate quest that left non-`rattle_test` compiler targets outside its scope
- [PR #263](https://github.com/kixel-ai/rattle/pull/263) - gates `//tests/errors/...`, `//tests/ffi/images/...`, and `flake.nix` in `scripts/rattle-proofs.sh` (coordinate on `full_gate_targets`)
- [PR #233](https://github.com/kixel-ai/rattle/pull/233) - splits `//compiler:proved` / `//compiler:verdicts` into shipped vs test suites in `scripts/rattle-proofs.sh`

## Hosts

- linux
- x86_64 - runs `unsupported_test`, audited `//compiler/...` test suites, and `quest test --tier gate` using cached `build/rattle`
