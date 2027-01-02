# [S] Support directory mod.rt for out-of-line native Rattle modules

## Goal

Support `{folder}/mod.rt` as an equivalent out-of-line native Rattle module layout alongside `{folder}.rt` in [`rattle/compiler/driver/src/modules.rt`](/rattle/compiler/driver/src/modules.rt), refuse every ambiguous sibling combination deterministically with accurate `LoadError::TwoFiles` diagnostics in [`rattle/compiler/cli/src/messages.rt`](/rattle/compiler/cli/src/messages.rt), and track `{folder}/mod.rt` in `Module::rival_paths()` for incremental and Bazel input invalidation — passing a pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` modified) with zero new axioms.

Non-goals: adding new `.rs` Rust-dialect module layouts (slated for deletion in [`/quest/m3/delete-rust-dialect-and-lang-rust.md`](/quest/m3/delete-rust-dialect-and-lang-rust.md)), modifying `crate_loader` in `rattle/compiler/resolve/tests/loader/src/lib.rt` (owned by [`/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md`](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md)), or running external `kixel-ai/snek#923` `mirtext`-reader fixtures inside `kixel-ai/rattle`.

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#234`): ✅ plan as a standalone `[S]` `m1` quest covering `{folder}/mod.rt` discovery, deterministic sibling-conflict refusal, accurate `LoadError::TwoFiles` diagnostics, and `Module::rival_paths()` tracking (rejected: inline fix because updating `LoadError::TwoFiles` touches `rattle/compiler/cli/src/messages.rt` and triggers a 5-stage bootstrap, while leaving `"which ends in .rs"` wrong violates fail-closed quality; closing in favor of flat `{folder}.rt` only because `mod.rs` is already supported while `.rs` is slated for deletion per [`VISION.md`](/VISION.md); editing `crate_loader` in `resolve/tests/loader` which collides with `crate-loader-cfg-erasure-and-cases-gate.md`).

- **1. Add `{folder}/mod.rt` discovery & uniform conflict detection in [`rattle/compiler/driver/src/modules.rt`](/rattle/compiler/driver/src/modules.rt#L495-L541):**
  - Update the module-layout doc comment ([`modules.rt:4-5`](/rattle/compiler/driver/src/modules.rt#L4-L5)), `names_in`, and `file_in` ([`modules.rt:495-541`](/rattle/compiler/driver/src/modules.rt#L495-L541)) to treat all four candidate locations uniformly: `{folder}.rt`, `{folder}/mod.rt`, `{folder}.rs`, and `{folder}/mod.rs`.
  - Refuse any ambiguous pair (including `{folder}.rt` + `{folder}/mod.rt`, `{folder}/mod.rt` + `{folder}/mod.rs`, `{folder}.rt` + `{folder}.rs`, and `{folder}.rs` + `{folder}/mod.rt`) deterministically with `LoadError::TwoFiles`.
  - Handle `ENOTDIR` when probing `{folder}/mod.{rt,rs}` while `{folder}` is a regular file without silently swallowing real permission or IO errors on `{folder}.rt`.
  - Keep already-working invariants intact: `Place::extension()` ([`modules.rt:276-282`](/rattle/compiler/driver/src/modules.rt#L276-L282)) already maps non-`.rs` `Route::ByName` paths to `Extension::Rt`, `locate()` already rejects `#[path = ".../mod.rt"]` via `LoadError::PathToContracts`, `children_of()` ([`rattle/compiler/driver/src/modules/paths.rt:29-35,92-104`](/rattle/compiler/driver/src/modules/paths.rt#L29-L35)) already sets nested submodule folders to `{parent.folder}/{bare}`, `included::surroundings()` ([`rattle/compiler/driver/src/modules/included.rt`](/rattle/compiler/driver/src/modules/included.rt)) already resolves `include_str!` relative to `place.path`, and `Session::is_in_place` ([`rattle/compiler/driver/src/modules/again.rt:43-50`](/rattle/compiler/driver/src/modules/again.rt#L43-L50)) already routes through `file_in`.
- **2. Track `{folder}/mod.rt` in `Module::rival_paths()` ([`rattle/compiler/driver/src/modules.rt:112-120`](/rattle/compiler/driver/src/modules.rt#L112-L120)):**
  - Include `{folder}/mod.rt` in `Module::rival_paths()` so incremental watch builds and Bazel input tracking ([`rattle/compiler/cli/rattle/src/inputs.rt:78-82`](/rattle/compiler/cli/rattle/src/inputs.rt#L78-L82)) invalidate cleanly whenever a conflicting `{folder}/mod.rt` sibling appears or disappears.
- **3. Fix `LoadError::TwoFiles` wording in [`rattle/compiler/cli/src/messages.rt:27-28`](/rattle/compiler/cli/src/messages.rt#L27-L28):**
  - Replace the hardcoded `"the module in {path} has a second file, which ends in \`.rs\`; remove one"` diagnostic with accurate wording (and optionally carry both colliding paths in `LoadError::TwoFiles`) so conflicts between `{folder}.rt` and `{folder}/mod.rt` (or any other pair) report the actual second file cleanly.
- **4. Proofs, tests & 5-stage bootstrap migration gate:**
  - Keep `file_in` loop-free (or update [`rattle/compiler/driver/proofs/Invariants/Modules.antt`](/rattle/compiler/driver/proofs/Invariants/Modules.antt) and [`rattle/compiler/driver/proofs/Answers/Modules.antt`](/rattle/compiler/driver/proofs/Answers/Modules.antt) if loop structure changes).
  - Add unit and CLI tests in [`rattle/compiler/driver/tests/src/paths.rt`](/rattle/compiler/driver/tests/src/paths.rt) and [`rattle/compiler/driver/tests/src/locations.rt`](/rattle/compiler/driver/tests/src/locations.rt) covering root and nested `mod.rt` modules, `include_str!` relative to `mod.rt`, every ambiguous sibling pair (`rt`+`mod.rt`, `mod.rt`+`mod.rs`, `rt`+`rs`, `rs`+`mod.rt`), `LoadError::PathToContracts` on `#[path = ".../mod.rt"]`, `ENOTDIR` when a regular file shares `{folder}`, and `rival_paths` / `read_again` invalidation.
  - Extend the end-to-end rival-file invalidation loop in [`rattle/tests/prover/recorded.sh:48`](/rattle/tests/prover/recorded.sh#L48) to include `part/mod.rt` alongside `part.rs` and `part/mod.rs`, and update the module-layout doc in [`rattle/tests/dialect/README.md:9`](/rattle/tests/dialect/README.md#L9) to list `name/mod.rt`.
  - **5-stage bootstrap trigger ([`AGENTS.md`](/AGENTS.md), [`scripts/rattle-proofs.sh:73`](/scripts/rattle-proofs.sh#L73)):** Editing `rattle/compiler/cli/src/messages.rt` hits `rattle/compiler/cli/*` (`touched_bootstrap=1`), so run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, document any migration notes in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md), explicitly run `bazel test //compiler/driver/tests:driver_tests_run //tests/prover:recorded_test` (since `quest test --tier gate` proves `driver_tests_test` without running `//compiler:runs`), and pass `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`).

## Closes

- [#234](https://github.com/kixel-ai/rattle/issues/234)

## Related

- [Delete Rust dialect and lang/rust](/quest/m3/delete-rust-dialect-and-lang-rust.md) - removes `.rs` / `mod.rs` long-term, leaving `.rt` / `mod.rt` as the sole module layouts
- [Run cfg erasure in crate_loader and gate compiler cases_test targets](/quest/m1/crate-loader-cfg-erasure-and-cases-gate.md) - owns `rattle/compiler/resolve/tests/loader/src/lib.rt` (kept disjoint)
- [PR #233](https://github.com/kixel-ai/rattle/pull/233) - may narrow `rattle/compiler/cli/*` bootstrap triggers in `scripts/rattle-proofs.sh`

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` modified) and proves `//library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
