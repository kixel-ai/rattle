# [S] Migrate remaining production modules and non-dialect tests off Rust dialect

## Goal

Remove every remaining `#![dialect(Rust)]` and `.rs` dependency from production compiler/stdlib modules and non-dialect tests—specifically `rattle/compiler/interpreter/src/language/{operators,floats}.rt`, `rattle/library/third_party/rust/std/src/os/unix/net.rt`, and non-dialect test suites under `rattle/library/{core,std}/tests/` and `rattle/compiler/`—so nothing outside `rattle/tests/dialect/` depends on the Rust dialect, cleanly unblocking full dialect removal.

Non-goals: removing the `#![dialect(Rust)]` language feature, `rattle/library/{core,std}/src/lang/rust*`, or `rattle/tests/dialect/` itself (owned by [`/quest/m4/delete-rust-dialect.md`](/quest/m4/delete-rust-dialect.md)), or changing native `.rt` runtime semantics.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ delete `.rs` Rust-dialect support in line with `rattle2/VISION.md` ("Native `.rt` → MIR only"), split cleanly into this `[S]` migration quest followed by [`/quest/m4/delete-rust-dialect.md`](/quest/m4/delete-rust-dialect.md) in `m4` so open `m2` PRs (`#46`, `#52`) land without merge conflicts (rejected: deleting compiler dialect machinery and migrating stdlib/interpreter modules in one oversized PR; keeping `.rs` dialect support).

- **Migrate production `#![dialect(Rust)]` modules to native `.rt`:**
  - [`/rattle/compiler/interpreter/src/language/operators.rt`](/rattle/compiler/interpreter/src/language/operators.rt) and [`/rattle/compiler/interpreter/src/language/floats.rt`](/rattle/compiler/interpreter/src/language/floats.rt): replace `#![dialect(Rust)]` with explicit checked/wrapping arithmetic and explicit NaN/float preconditions/contracts (also closing the `THREAT_MODEL_DETAILS.md` caveat that *"Two modules of the interpreter are in the dialect, so their float operations have no clause about NaN"*).
  - [`/rattle/library/third_party/rust/std/src/os/unix/net.rt`](/rattle/library/third_party/rust/std/src/os/unix/net.rt): migrate off `#![dialect(Rust)]` to native `.rt` with explicit contracts/proofs while keeping `UnixStream`/`UnixListener`/`UnixDatagram` public APIs unchanged.
- **Migrate non-dialect tests using `.rs` or `#![dialect(Rust)]`:**
  - Convert or retire the `.rs` / `#![dialect(Rust)]` test cases in `rattle/compiler/interpreter/tests/src/lib.rt`, `rattle/compiler/proving/proof-terms/tests/examples/**/*.rs`, `rattle/library/core/tests/operators/src/{checked,called}.rt`, `rattle/library/std/tests/**` (`cells/lent_as_cell.rs`, `dangling/*.rs`, `system/plain_streams/src/main.rs`, `collections/ordered/src/main.rt`, `system/refused_flags/src/main.rt`, `system/dns/{messages,server}.rt`), and any dialect fixtures added by PR `#52` (`rattle/tests/unproved/contract_list/src/*.rs` if landed), preserving equivalent native `.rt` coverage for every non-dialect invariant tested.
- **Verification:**
  - Confirm `rg '#!\[dialect\(' rattle/compiler rattle/library` and `find rattle/compiler rattle/library -name '*.rs' -not -path 'rattle/compiler/antt-facade/*'` return zero hits.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (if compiler sources changed, confirming byte-identical stages 4 and 5) and run `bazel test //library/core/... //library/std/... //compiler/interpreter/... //compiler:proved //compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Delete Rust-dialect (.rs) compiler, stdlib, and test machinery](/quest/m4/delete-rust-dialect.md) - follow-up quest that deletes the dialect feature and `lang/rust` shims
- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - open PR `#52` adds `.rs` test fixtures under `rattle/tests/unproved/contract_list/`

## Hosts

- linux
- x86_64 - re-proves `library/core..std`, `compiler/interpreter`, `//compiler:proved`, and `//compiler:verdicts`
