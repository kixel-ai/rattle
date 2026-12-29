# [S] Fix four release-build failures in antt-elab library tests

## Goal

Diagnose and fix the release-only rejection in `tests::the_elaborators_own_work::a_limit_refuses_dear_work_for_a_blank_as_a_limit` and align the three dev-profile-assuming `antt-elab` library tests so `cargo test --release -p antt-elab --lib` passes cleanly on `x86_64-linux`, with targeted release regression filters in [`quest.toml`](/quest.toml) and full compiler/stdlib re-proving if any non-test `antt-elab` code changes.

Non-goals: running all 6,336 `antt-elab` release tests inside `quest.toml`'s fast PR gate, or weakening the debug/release verdict-parity rule in [`antt/docs/debug-only-checks.md`](/antt/docs/debug-only-checks.md#L33-L37).

## Plan

Decided 2026-12-28 (triage, `/quest-import`): ✅ reproduce, diagnose, and fix all four `cargo test --release -p antt-elab --lib` failures and add targeted release filter coverage in `quest.toml` (rejected: closing `#42` as a dev-only test suite, which could hide a real release-build verdict or stack-budget bug in Test 4; attempting a tiny inline fix before diagnosing Test 4, which may require non-test `antt-elab` changes, bootstrap, and full proofs; running all 6,336 release tests in `phase = "fast"`).

- **Reproduce all four release failures:**
  - Run `RUSTFLAGS='-C link-arg=-Wl,--build-id=sha1' cargo test --release -p antt-elab --lib` (both parallel and `--test-threads=1`) on `x86_64-linux` with the pinned nightly toolchain, capturing `{shown}: {first:?}` for Test 4 ([`antt/crates/antt-elab/src/tests/the_elaborators_own_work.rs`](/antt/crates/antt-elab/src/tests/the_elaborators_own_work.rs#L737-L801)).
- **Diagnose and fix Test 4 (`a_limit_refuses_dear_work_for_a_blank_as_a_limit`):**
  - Identify the root cause of the `left: Rejected, right: Admitted` failure under release settings ([`antt/Cargo.toml`](/antt/Cargo.toml#L128-L147): `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`, `overflow-checks = true`) — specifically distinguishing release stack-frame blowup on `deep = 200_000` (or another case's budget) from a debug/release verdict divergence violating [`antt/docs/debug-only-checks.md`](/antt/docs/debug-only-checks.md#L33-L37).
  - Fix the underlying bug cleanly without weakening verdict parity or loosening test assertions.
- **Fix Tests 1–3 (dev-profile assumptions):**
  - **Test 1 (`tests::modules::the_scope_check_that_elaborates_nothing_is_held_to_the_real_one`):** Gate `COMPARED.push(...)` in [`antt/crates/antt-elab/src/session/walks.rs`](/antt/crates/antt-elab/src/session/walks.rs#L825-L835) consistently with `debug_assertions` so it matches the assertion in [`antt/crates/antt-elab/src/tests/modules.rs`](/antt/crates/antt-elab/src/tests/modules.rs#L1888-L1892) (and verify the `FaultAt::NamesAloneForget` check right below it holds in release builds). Update [`antt/docs/debug-only-checks.md`](/antt/docs/debug-only-checks.md#L162) if `python3 antt/tools/debug-only-places/places.py --check` requires a place-count update for `session/walks.rs::make`.
  - **Test 2 (`tests::scope::the_walks_over_the_operator_index_are_paid_for_by_what_is_read`):** Scale the import count or `walks` lower bound by `OPS_CHECK_SHARE` in [`antt/crates/antt-elab/src/tests/scope.rs`](/antt/crates/antt-elab/src/tests/scope.rs#L610-L618), matching [`antt/crates/antt-elab/src/tests/scope.rs`](/antt/crates/antt-elab/src/tests/scope.rs#L792), [`antt/crates/antt-elab/src/scope.rs`](/antt/crates/antt-elab/src/scope.rs#L1230), and [`antt/crates/antt-elab/src/scope/ops.rs`](/antt/crates/antt-elab/src/scope/ops.rs#L445).
  - **Test 3 (`tests::modules::a_declaration_keyed_inside_many_blocks_does_not_overflow_the_stack`):** Dynamically calibrate stack/depth sizing in [`antt/crates/antt-elab/src/tests/modules.rs`](/antt/crates/antt-elab/src/tests/modules.rs#L24812-L24831) against the observed block limit rather than hardcoding dev-profile frame sizes, so the test verifies graceful stack refusal without overflow in both dev and release builds.
- **Regression gate & verification:**
  - Add targeted release regression test filters (covering all four tests, including `a_limit_refuses_dear_work_for_a_blank_as_a_limit`) to `antt-tests` in [`quest.toml`](/quest.toml#L35) without bloating `phase = "fast"`.
  - Verify full `RUSTFLAGS='-C link-arg=-Wl,--build-id=sha1' cargo test --release -p antt-elab --lib`, dev `cargo test -p antt-elab --lib`, and `python3 antt/tools/debug-only-places/places.py --check` all pass.
  - Per `AGENTS.md`: if any non-test `antt-elab` code changes, rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` and verify `antt-tests`, `bootstrap-static`, `reference-check`, `rattle-library-proofs` (`library/core..std`), and `rattle-compiler-proofs` (`//compiler:proved`, `//compiler:verdicts`) pass on `x86_64-linux` with zero new axioms.

## Closes

- [#42](https://github.com/kixel-ai/rattle/issues/42)

## Hosts

- linux
- x86_64 - reproduces and verifies `cargo test --release -p antt-elab --lib`, `places.py --check`, and any required `./bootstrap.sh build/rattle` + Bazel proof gates
