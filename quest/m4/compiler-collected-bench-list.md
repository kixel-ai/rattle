# [M] Add compiler-collected bench registration and rattle bench-list

## Goal

Implement Part 1 of `#243` only: add harness-agnostic `#[bench]` collection and `rattle bench-list` mirroring `#[test]` / `rattle test-list` ([`rattle/compiler/driver/src/testing.rt`](/rattle/compiler/driver/src/testing.rt), [`rattle/compiler/cli/rattle/src/testing.rt`](/rattle/compiler/cli/rattle/src/testing.rt)), erasing `#[bench]` items in shipped builds with `check_unchanged` verification, emitting deterministic `{id, path, file, line, attrs}` descriptors, registering the new subcommand/flags in [`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt), and incurring zero proving or build cost on benchless crates — passing a pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` modified) with zero new axioms.

Non-goals: adding Part 2 (`core::hint::client_request` SwoleSim client-request intrinsic) to `kixel-ai/rattle` (**rejected** by maintainer; see `## Plan`), embedding `swole`-specific types or harness protocols into Rattle, adding `#[link_section]` / `#[used]` / proc-macros ([`rattle/docs/REFERENCE.md:731`](/rattle/docs/REFERENCE.md#L731)), or running benchmarks directly inside `rattle`.

## Plan

Decided 2027-01-01 (maintainer, `/quest-import` `#243`): ✅ implement Part 1 ONLY — harness-agnostic `#[bench]` collection and `rattle bench-list` mirroring `#[test]` / `rattle test-list` — and **reject** Part 2 (`core::hint::client_request` SwoleSim intrinsic) from `kixel-ai/rattle` (rejected: adding `core::hint::client_request` because (1) modeling a simulator-state-mutating probe as side-effect-free in `rattle/logic/semantics` is unsound and allows `mir2llvm`/O3 to CSE, hoist out of loops, reorder across the benchmarked call, or DCE it, (2) it contradicts `x86-model`'s architectural semantics for `xchg rbx, rbx`, which does not write an arbitrary `usize` to `rdx` on real x86-64 hardware and breaks `IsCompiledFrom`, (3) it couples `core`, MIR, `rattle/logic`, and 5-stage bootstrap to one profiler's wire ABI, and (4) it is unnecessary because `#[bench]` items are erased from shipped crates via `check_unchanged`, so shipped user crates stay 100% zero-axiom while `swole`/`snek`'s external benchmark harness binary links a ~15-line C/inline-asm `swole_client_request` stub with zero crate axioms; also rejected: scraping source text in `snek`/`swole` which breaks on `macro_rules!`, `#[cfg]`, and module paths and cannot enforce `check_unchanged` erasure).

- **Verified architecture boundary (`core::hint` vs `#[test]`/`test-list`):**
  - [`rattle/library/core/src/hint.rt:1-54`](/rattle/library/core/src/hint.rt#L1-L54), [`rattle/compiler/mir/src/operator.rt:114-117`](/rattle/compiler/mir/src/operator.rt#L114-L117), [`rattle/logic/semantics/language/src/Syntax.antt:150-152`](/rattle/logic/semantics/language/src/Syntax.antt#L150-L152), [`rattle/logic/semantics/denotation/src/Intrinsics.antt:136-137`](/rattle/logic/semantics/denotation/src/Intrinsics.antt#L136-L137), and [`rattle/compiler/lower/src/emitter/calls.rt:578,687,690,707`](/rattle/compiler/lower/src/emitter/calls.rt#L578) remain untouched (zero new intrinsics, zero `rattle/logic/` changes, zero `mir_file.rt:113-127` relaxation).
  - Existing `#[test]` discovery and erasure live in [`rattle/compiler/driver/src/testing.rt:1-152`](/rattle/compiler/driver/src/testing.rt#L1-L152) and [`rattle/compiler/cli/rattle/src/testing.rt:1-105`](/rattle/compiler/cli/rattle/src/testing.rt#L1-L105), using `Tests::Erased` / `Tests::Kept` / `Tests::Compared` + `session.check_unchanged(&shipped, pool)` to guarantee test code cannot perturb shipped MIR.
- **1. Harness-agnostic `#[bench]` attribute & shipped-build erasure:**
  - Recognize `#[bench]` (and optional `#[ignore]` / bench-only `#[cfg(bench)]` gating parallel to `#[test]` / `#[cfg(test)]`) in expansion/resolve/driver without coupling to any `swole`-specific types (accepting harness-agnostic benchmark functions so `swole`/`snek` or any runner can drive them).
  - Erase `#[bench]` items completely in shipped builds (`rattle build`, `rattle mir`, `rattle theorem`, `rattle verdict`), and enforce `check_unchanged` in bench-enabled builds so `#[bench]` items can never alter shipped MIR (noting per [`rattle/compiler/driver/src/testing.rt:10-11`](/rattle/compiler/driver/src/testing.rt#L10-L11) that `check_unchanged` compares MIR only and does not cover items with no MIR such as type aliases or `.rs`-rooted crates unless a separate contract comparison is added).
  - Short-circuit completely when a crate defines zero `#[bench]` items (zero extra proving, erasure-diff, or lowering cost on benchless crates; coordinate with PR `#263`'s empty-test short-circuiting).
- **2. `rattle bench-list` CLI subcommand & deterministic descriptors:**
  - Register `bench-list` (and any bench-inclusion flag) in [`rattle/compiler/cli/src/arguments.rt`](/rattle/compiler/cli/src/arguments.rt) and [`rattle/compiler/cli/src/steps.rt`](/rattle/compiler/cli/src/steps.rt) (updating the exhaustive per-step allowlist if [`/quest/m2/fail-closed-rattle-cli-and-tracking.md`](/quest/m2/fail-closed-rattle-cli-and-tracking.md) / PR `#133` has landed).
  - Emit deterministic, source-ordered descriptors containing `{id, path, file, line, attrs}` (canonical `ItemId`, full module path, crate-relative file path, 1-based line number, and recognized benchmark attributes such as `ignore`) in a clean machine-readable format (JSONL/JSON) matching `rattle`'s agent-first CLI conventions.
  - Fail closed on invalid `#[bench]` placement, duplicate/conflicting descriptors, or `check_unchanged` violations; handle zero-bench crates cleanly and predictably.
- **3. Tests & 5-stage bootstrap migration gate:**
  - Add driver and CLI tests covering:
    1. Deterministic `{id, path, file, line, attrs}` output across nested modules, `macro_rules!`-expanded `#[bench]` items, and `#[cfg]`-gated benchmarks.
    2. Complete erasure in shipped builds (`check_unchanged` passes for valid `#[bench]` items and fails loudly if a `#[bench]` item attempts to perturb shipped code).
    3. Zero-cost / clean behavior on benchless crates.
    4. CLI flag validation in `arguments.rt` (rejecting invalid flag combinations fail-closed).
  - **5-stage bootstrap trigger ([`AGENTS.md`](/AGENTS.md)):** Because `rattle/compiler/cli/**` changes, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, document CLI migration notes in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md), and pass `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`).

## Closes

- [#243](https://github.com/kixel-ai/rattle/issues/243)

## Related

- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - PR `#133` adds the exhaustive per-step option allowlist in `arguments.rt`
- [PR #263](https://github.com/kixel-ai/rattle/pull/263) - related short-circuiting of empty test contracts (preserve zero cost on benchless crates)

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` modified) and proves `//library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
