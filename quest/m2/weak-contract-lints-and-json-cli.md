# [M] Add --weak-contracts linting and machine-readable JSON CLI outputs

## Goal

Give coding agents and CI first-class machine-readable inspection and weak-contract detection directly from `rattle` and `antt`: add `rattle theorem --weak-contracts` (warning when an `ensures` is tautological or a `requires` is unsatisfiable), `rattle contract-list` JSON export, `--diagnostic-format json` across `rattle` single-shot `build`, `contracts`, `theorem`, and `verdict` commands, and `antt report --goals` JSON output—all opt-in with unchanged default verdicts and terminal output.

Non-goals: rejecting weak contracts by default, changing verdict bytes or exit codes when flags are unset, streaming JSON over `--incremental`/`--watch` line protocols, or building a separate package manager/LSP wrapper.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ prioritize agent-first structured CLI interfaces and weak-contract detection in `m2` to reduce agent proof-loop overhead and catch vacuous AI-written contracts across `kixel-ai/rattle2`, `moq`, `kodecs`, and `klaw`.

- **Weak-contract linting (`rattle theorem --weak-contracts`):**
  - Port [`openrattleorg/rattle#1250`](https://github.com/openrattleorg/rattle/pull/1250) (also in `rattle-foundation/rattle#9`) in [`rattle/compiler/proving/statements/src/`](/rattle/compiler/proving/statements/src/) and [`rattle/compiler/cli/rattle/src/`](/rattle/compiler/cli/rattle/src/): when `--weak-contracts` is passed, query AnTT on whether each function's `requires` implies `⊥` (never met) or `requires -> ensures` holds for every possible return value (tautological), emitting warnings to stderr without altering the verdict, exit code, or theorem output.
  - Add tests proving a tautological `ensures` (e.g. `result < 256` on `u8`) and an unsatisfiable `requires` emit warnings with source spans while genuine contracts produce zero warnings.
- **Contract export (`rattle contract-list`):**
  - Port `rattle-foundation/rattle#198`: add a `contract-list` CLI subcommand outputting one JSON record per function (path, file/line, generics, parameters, return type, attributes like `#[total]`/`#[unconfined]`/`unsafe`, and each `requires`/`ensures`/`always` clause text) so `snek` and contract-review tools never regex-scrape `.rt` files.
- **Structured diagnostics (`--diagnostic-format json` on `build`, `contracts`, `theorem`, and `verdict`):**
  - Port [`anthropics/rattle#108`](https://github.com/anthropics/rattle/pull/108) for single-shot `rattle build` and extend the same versioned JSON diagnostic schema to the proving steps (`contracts`, `theorem`, and `verdict`) so agents receive structured categories, byte spans, and macro expansion frames on contract/proof failures as well as compile errors while keeping default stderr/exit behavior unchanged when omitted.
  - Explicitly refuse combining `--diagnostic-format json` with `--incremental` or `--watch` (which use the line-oriented `ok`/`failed` stdout protocol in [`rattle/compiler/cli/rattle/src/build/incremental.rt`](/rattle/compiler/cli/rattle/src/build/incremental.rt#L232-L235)) with a clear usage error and regression test so stdout framing cannot collide.
  - Also improve missing `--contracts` dependency diagnostics on `PartPasses` failure ([`anthropics/rattle#1519`](https://github.com/anthropics/rattle/pull/1519)) so agents see the real root cause instead of a misleading split-function hint.
- **Project-level open goals (`antt report --goals`):**
  - Port `rattle-foundation/rattle` (`antt/crates/antt-cli` `#127`): include open proof goals in project-wide `antt report --json` output on request (consistent with single-file reports and warm caches).
- **Provenance & verification:**
  - Record Apache-2.0 provenance for every ported patch and document the new flags and JSON schemas in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) and [`antt/docs/tooling.md`](/antt/docs/tooling.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (byte-identical stages 4 and 5 on `x86_64-linux`) and verify `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and runs `//compiler:proved` and `//compiler:verdicts`
