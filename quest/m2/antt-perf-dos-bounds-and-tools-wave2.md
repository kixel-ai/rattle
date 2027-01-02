# [M] Port AnTT performance, DoS limit bounds, grind, IDE, and tool fixes

## Goal

Port verified Apache-2.0 AnTT performance optimizations, wire/core/print/tactic DoS size bounds, `grind` counterexample upgrades, IDE goal-at-failing-step reporting (`antt info` prints `⊢ <expected>` at mismatch spans), and standalone AnTT tool/crate hygiene fixes (`Error::as_found` trace ordering, `carry-nat`/`carry-text` flag validation, `antt-export` `Withheld` handling, `antt-native` literal validation, `antt-appendvec` ZST/alignment check), verified with the full `antt/devloop.sh` suite (including `incremental_oracle`, `parallel_oracle`, and `surface_steps_oracle`) per [`AGENTS.md`](/AGENTS.md).

Non-goals: duplicating `#105`/`#98`/`#488` AnTT speedups (PR `#29`), LEB128/symlink deserialization hardening (PR `#49`), or AnTT F-class soundness fixes (isolated in [`/quest/m2/antt-barred-operators-and-soundness-wave2.md`](/quest/m2/antt-barred-operators-and-soundness-wave2.md) so perf/limit changes never hold up closing `E280`).

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2; split from `E280` soundness during PR `#206` review): ✅ isolate AnTT perf, DoS-limit, `grind`, IDE, and tool ports into their own `[M]` `m2` quest verified with full `antt/devloop.sh` (per `AGENTS.md`'s rule for limit edits).

- **AnTT performance, DoS size bounds, and `grind` upgrades (`openrattleorg/rattle#8916`, `#1958`, `#9001`, `anthropics/rattle#127`, Apache-2.0):**
  - Performance: single-pass sorted level summands (`80467f37`), DAG-visited shared cofibrations/levels (`c95ac06a`), O(1) `Said::ways` + `Tree::find_all` dedup for long `use` lines (`26e0ec94`, `671057cd`), `antt-matches` O(N²) duplicate-name removal (`ef256f4b`), and [`anthropics/rattle#127`](https://github.com/anthropics/rattle/pull/127) (avoid per-AST-node `Vec` alloc in `antt-elab/src/values/read.rs`).
  - DoS & limit bounds: bound `cc` lambda-call rounds at 65,536 (`e82e6557`), plus wire/core/print/elab size-explosion bounds (`43269e9c`, `bd3f6c35`, `a85f4fbe`, `6f0a20f5`, `b117dec0`, `bcb8fe78`, `abca1c26`, `44728670`).
  - `grind` & refiner ergonomics: optional-element, free-list-index, and named-type counterexample synthesis (`fa11294b`, `6d22d1b6`, `237c1c1a`), and refiner keeping first error (`d5ceda38`).
  - Evaluate `openrattleorg/rattle#1823`–`#1826` (indexed `no_confusion`, `unfold … in` lifted over recursive calls, match after dimension, call-in-type split args): include only self-contained non-invasive pieces if cleanly scoped, otherwise file a focused follow-up issue.
- **IDE goal-at-failing-step ([`antt/crates/antt-elab/src/ide.rs`](/antt/crates/antt-elab/src/ide.rs)):**
  - Port `petr-bauch/rattle#1` (`405f2e6`, Apache-2.0): register expected type as goal on `TypeMismatch`/`ExpectedRecord`/`ExpectedType`/`ExpectedFunctionType` spans so `antt info` at a failing tactic step prints `⊢ <expected>`, and fix the printed-text differ when a side hits the step limit.
- **AnTT terms, export, native, appendvec, and script fixes (`anthropics/rattle`, Apache-2.0):**
  - [`anthropics/rattle#1538`](https://github.com/anthropics/rattle/pull/1538): preserve first-read deduplicated `Trace` order in [`antt/crates/antt-terms/src/error.rs:389`](/antt/crates/antt-terms/src/error.rs#L389) (`Error::as_found`).
  - [`anthropics/rattle#1602`](https://github.com/anthropics/rattle/pull/1602) & [`#291`](https://github.com/anthropics/rattle/pull/291): reject unknown flags in [`antt/tools/carry-nat/carry_nat.py`](/antt/tools/carry-nat/carry_nat.py) and [`antt/tools/carry-text/carry_text.py`](/antt/tools/carry-text/carry_text.py) instead of silently overwriting `lib/native/src/`.
  - [`anthropics/rattle#172`](https://github.com/anthropics/rattle/pull/172) (`antt-export` handling `DefBody::Withheld` without `unreachable!`), [`#175`](https://github.com/anthropics/rattle/pull/175) (`antt-native` `ScalarLiterals::reduce` fallible validation), and [`#1641`](https://github.com/anthropics/rattle/pull/1641) (`antt-appendvec` compile-time `const` ZST/alignment assertion).
- **Provenance & verification:**
  - Record full Apache-2.0 provenance in commit messages; confirm `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` remain intact across all Cargo profiles.
  - Because this quest edits limits (the `cc` round cap and wire/core/print/elab bounds), run the **full `antt/devloop.sh`** (not only `--landing`, so `incremental_oracle`, `parallel_oracle`, and `surface_steps_oracle` verify fresh/cached/multi-threaded parity per [`AGENTS.md`](/AGENTS.md)), `rattle/bootstrap/check-static.sh` on Linux and macOS, and `quest test --tier gate` verifying `//library/{core..std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Close AnTT barred-operator soundness (E280) and remaining AnTT soundness rows](/quest/m2/antt-barred-operators-and-soundness-wave2.md) - sibling `m2` AnTT soundness quest
- [PR #29](https://github.com/kixel-ai/rattle/pull/29) - landed the `#105`/`#98`/`#488` AnTT speedups this quest builds on
- [Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - sibling `m2` PR (`#49`)

## Hosts

- linux
- x86_64 - runs full `antt/devloop.sh`, `bootstrap-static`, and full Rattle proofs
- macos - verifies `rattle/bootstrap/check-static.sh` stays green
