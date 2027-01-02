# [S] Close AnTT barred-operator soundness (E280) and remaining AnTT soundness rows

## Goal

Close the general `E280` barred-operator soundness class (plus `E279`, `R133`, `E37`), fix the `symbols_reached` `DefBody::Withheld` elaborator bug (`checked.rs`), and close the fail-open exit-code gap in `antt/tools/second-reading/fresh.sh` — all inside `antt/` with zero kernel soundness regressions, preserved `overflow-checks = true` / `antt-appendvec` `debug-assertions = true`, and full negative rejection tests.

Non-goals: duplicating `C93`/`C104`/`C117`/`C125` cache fixes (PR `#45`), `E291`/`C116`/`E273` and `E280`'s axiom-boundary case (PR `#48`), `E281` and the standing `E280` member rows (`E172`, `E190`, `E269`, `E302`, `R89`, `R101`, `R111`, `R131`, owned by [`/quest/m2/compiler-contract-and-tcb-soundness.md`](/quest/m2/compiler-contract-and-tcb-soundness.md), PR `#46`), `R129` (owned by [`/quest/m2/close-antt-matcher-mount-and-elaborator-bugs.md`](/quest/m2/close-antt-matcher-mount-and-elaborator-bugs.md)), `R139` (owned by [`/quest/m2/antt-fail-closed-tactics-and-patterns.md`](/quest/m2/antt-fail-closed-tactics-and-patterns.md)), AnTT perf/DoS limits/IDE/tool ports (split into [`/quest/m2/antt-perf-dos-bounds-and-tools-wave2.md`](/quest/m2/antt-perf-dos-bounds-and-tools-wave2.md) so perf or limit changes never delay closing an F-class soundness hole), or Rattle `.rt` compiler soundness fixes (owned by [`/quest/m2/close-dyn-prover-and-cli-soundness-holes.md`](/quest/m2/close-dyn-prover-and-cli-soundness-holes.md)).

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2; split from perf/limit ports during PR `#206` review): ✅ keep pure AnTT F-class soundness fixes in their own small `[S]` quest so `E280` closes rapidly without being held up by performance, DoS-limit, or tool ports.

- **Full `E280` (+ `E279`) barred-operator fix (`antt/crates/antt-elab/`):**
  - Port `openrattleorg/rattle` commits `f962c367b1` + `8e68a10ea8` (`fixity/barred.rs`, Apache-2.0, also ported in `rattlex-org/rattlex#43`): keep hidden, covered, and host-refused operators in `optable` as `Barred`, run a second pass, and refuse ambiguous/barred readings while preserving self-signed notations (zero kernel changes).
  - **Three-way `E280` close-out rule:** [`/quest/m2/compiler-contract-and-tcb-soundness.md`](/quest/m2/compiler-contract-and-tcb-soundness.md) (PR `#46`) closes `E281` and the standing `E280` member rows (`E172`, `E190`, `E269`, `E302`, `R89`, `R101`, `R111`, `R131`), [`/quest/m2/antt-elaborator-axiom-soundness.md`](/quest/m2/antt-elaborator-axiom-soundness.md) (PR `#48`) closes `E280`'s axiom-boundary fallback, and this quest closes the general barred-operator mechanism across all modules. Mark top-level `E280` fully closed in [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) only once all three quests have landed.
- **Remaining unported AnTT elaborator soundness rows & `Withheld` bug (`antt/crates/antt-elab/`):**
  - Cross-check and port `bmarti44/rattled` AnTT rows (Apache-2.0): `AnTT-R133` (instance lookup premature apartness) and `AnTT-E37` (prelude name shadowed by operator), plus regression test cases from `ever-guild/rattle` PRs `#155` (`plugin_looks.rs` both import orders) and `#156` (operator scoping).
  - Port `petr-bauch/rattle#7` (`3bea7f92`, Apache-2.0): fix `symbols_reached` in [`antt/crates/antt-elab/src/session/checked.rs:1118`](/antt/crates/antt-elab/src/session/checked.rs#L1118) to skip `DefBody::Withheld` on unused record fields instead of raising `Resource::Body`, with regression test `compute_ignores_withheld_unused_record_field`.
- **Second-reading gate fail-closed fix ([`antt/tools/second-reading/fresh.sh`](/antt/tools/second-reading/fresh.sh)):**
  - Port [`anthropics/rattle#297`](https://github.com/anthropics/rattle/pull/297) (Apache-2.0): check exit codes of both `antt check` runs in `fresh.sh` so two identically failing checks never pass the second-reading gate.
- **Provenance & verification:**
  - Record full Apache-2.0 provenance in commit messages; confirm `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` remain intact across all Cargo profiles.
  - Add negative rejection fixtures under `antt/fixtures/surface/reject/` (and `libraries/` for multi-module cases) and unit tests for every closed row.
  - Run `antt/devloop.sh --landing` on `x86_64-linux`, `rattle/bootstrap/check-static.sh` on Linux and macOS, and `quest test --tier pr` / `quest test --tier gate` verifying `//library/{core..std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` PR (`#46`) owning `E281` and the standing `E280` member rows
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - sibling `m2` PR (`#48`) owning `E280`'s axiom-boundary fallback
- [Port AnTT performance, DoS limit bounds, grind, IDE, and tool fixes](/quest/m2/antt-perf-dos-bounds-and-tools-wave2.md) - sibling `m2` AnTT perf/limits/tools quest
- [Close unported dyn, prover, contract, and CLI soundness holes](/quest/m2/close-dyn-prover-and-cli-soundness-holes.md) - sibling `m2` compiler/CLI soundness quest
- [Close AnTT mount symlink (E289) and open elaborator/matcher bugs (R74, R129, R73, C127)](/quest/m2/close-antt-matcher-mount-and-elaborator-bugs.md) - sibling `m2` quest owning `R129`; `bmarti44/rattled`'s `AnTT-R129` fix is a reference for it
- [Refuse silent data witness fabrication, catch-all pattern typos, and axiom smuggling in AnTT](/quest/m2/antt-fail-closed-tactics-and-patterns.md) - sibling `m2` quest owning `R139`; `bmarti44/rattled`'s `AnTT-R139` fix (`rw` past 64 variables) is a reference for it

## Hosts

- linux
- x86_64 - runs `antt/devloop.sh --landing`, `bootstrap-static`, and full Rattle proofs
- macos - verifies `rattle/bootstrap/check-static.sh` stays green
