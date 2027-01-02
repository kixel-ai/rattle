# [M] Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)

## Goal

Close the open `F` (false-statement) elaborator soundness bugs documented in [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md#L18-L25) (`E291`, `E280`, `C116`, `E273`) with rejection fixtures and unit tests, so unreadable modules, hidden/refused operators, and non-deterministic tactic/implicit inference inside or beneath allowed axioms fail closed instead of silently changing meaning.

Non-goals: rewriting AnTT's general tactic heuristics outside axiom/statement positions, or closing cache-layer `F` bugs (owned by [the cache soundness fixes](https://github.com/kixel-ai/rattle/pull/45)).

## Plan

- **`E291` (unreadable / deep-symlink / unparsed module fail-closed):**
  - Fail hard on filesystem permission errors, symlink-depth limits, unparseable module headers, or broken intra-project symlinks instead of silently hiding the file and letting a mount or stale interface shadow it. Reference implementations: [`anthropics/rattle#1616`](https://github.com/anthropics/rattle/pull/1616) and `openrattleorg/rattle` / `rattle-foundation/rattle` (`E291` in `antt-elab`); record Apache-2.0 provenance if ported.
- **`E280` (hidden or refused operators):**
  - Note [`antt/docs/soundness-record.md:715`](/antt/docs/soundness-record.md#L715): four prior cures were tried and each broke valid notations defined from their own signs. Strictly refuse hidden/refused operator fallbacks in or beneath allowed axiom statements, without rejecting self-signed notations. Don't design a second general cure: the operator-table mechanism belongs to the barred-operator quest below. If that one lands first, only the axiom-statement fixtures remain here.
  - Scope boundary with [`/quest/m2/compiler-contract-and-tcb-soundness.md`](/quest/m2/compiler-contract-and-tcb-soundness.md) and [`/quest/m2/antt-barred-operators-and-soundness-wave2.md`](/quest/m2/antt-barred-operators-and-soundness-wave2.md): `compiler-contract-and-tcb-soundness.md` (PR `#46`) closes `E281` and the standing `E280` member rows listed at [`antt/docs/soundness-record.md:21`](/antt/docs/soundness-record.md#L21) (`E172`, `E190`, `E269`, `E302`, `R89`, `R101`, `R111`, `R131`), this quest closes `E280`'s axiom-boundary fallback, and `antt-barred-operators-and-soundness-wave2.md` closes the general barred-operator mechanism across all modules; mark the top-level `E280` class fully closed in `soundness-record.md` only once all three quests have landed.
- **`C116` (deterministic axiom statements):**
  - Reject tactic calls (`grind`, `simp`, `first_of`, etc.) and unforced implicits/instances/`unfold ... in` elaborations inside and beneath declared `axiom` statements (or enforce strict source/interface invariance so an axiom's elaborated term cannot depend on step limits, import order, or interface vs source checking). Consult the 635-axiom corpus census in [`openrattleorg/rattle#1612`](https://github.com/openrattleorg/rattle/issues/1612) to scope migration cost across `antt/lib` and `rattle/logic`.
- **`E273` (plugin tactic set resolution):**
  - Fail closed when a library line selecting a plugin tactic's instance set is missing or altered rather than silently continuing with an empty set.
- **Verification:**
  - Add surface-language negative test fixtures under `antt/fixtures/surface/reject/` (and `antt/fixtures/surface/libraries/` for multi-module cases; do not place `.antt` files in `antt/fixtures/reject/`, which is `.core.antt`-only per `fixture_gate.rs`) plus `antt-elab` unit tests reproducing each closed class.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` so Bazel exercises the tightened AnTT elaborator, then verify `antt/lib`, `antt/lib/reals`, `antt/port/seplogic`, `rattle/logic`, `rattle/library/core..std`, and `//compiler:proved` still check cleanly, and update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) and [`antt/docs/overview.md`](/antt/docs/overview.md).

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - closes `E281` and the standing `E280` member rows (`E172`, `E190`, `E269`, `E302`, `R89`, `R101`, `R111`, `R131`)
- [Close AnTT barred-operator soundness (E280) and remaining AnTT soundness rows](/quest/m2/antt-barred-operators-and-soundness-wave2.md) - closes the general barred-operator mechanism across all modules so top-level `E280` closes once all three quests land

## Hosts

- linux
- x86_64 - verifies full Rattle logic and standard library compatibility after tightening elaborator rules
