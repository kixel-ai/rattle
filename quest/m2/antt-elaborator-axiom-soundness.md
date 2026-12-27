# [M] Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)

## Goal

Close the open `F` (false-statement) elaborator soundness bugs documented in [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md#L19-L40) (`E291`, `E280`, `C116`, `E273`) with rejection fixtures and unit tests, so unreadable modules, hidden/refused operators, and non-deterministic tactic/implicit inference inside or beneath allowed axioms fail closed instead of silently changing meaning.

Non-goals: rewriting AnTT's general tactic heuristics outside axiom/statement positions, or closing cache-layer `F` bugs (owned by [`/quest/m2/antt-cache-soundness.md`](/quest/m2/antt-cache-soundness.md)).

## Plan

- **`E291` (unreadable / deep-symlink / unparsed module fail-closed):**
  - Fail hard on filesystem permission errors, symlink-depth limits, unparseable module headers, or broken intra-project symlinks instead of silently hiding the file and letting a mount or stale interface shadow it.
- **`E280` (hidden or refused operators):**
  - Emit a hard elaboration error when an operator is hidden or refused at a syntactic site rather than silently falling back to another operator, a plain identifier, or a built-in connective.
- **`C116` (deterministic axiom statements):**
  - Reject tactic calls (`grind`, `simp`, `first_of`, etc.) and unforced implicits/instances/`unfold ... in` elaborations inside and beneath declared `axiom` statements (or enforce strict source/interface invariance so an axiom's elaborated term cannot depend on step limits, import order, or interface vs source checking).
- **`E273` (plugin tactic set resolution):**
  - Fail closed when a library line selecting a plugin tactic's instance set is missing or altered rather than silently continuing with an empty set.
- **Verification:**
  - Add negative test fixtures in `antt/fixtures/reject/` and `antt-elab` tests reproducing each closed class.
  - Verify `antt/lib`, `antt/lib/reals`, `antt/port/seplogic`, `rattle/logic`, and `rattle/library/core..std` still check cleanly (fixing any benign text that relied on silent fallback), and update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) and [`antt/docs/overview.md`](/antt/docs/overview.md).

## Hosts

- linux
- x86_64 - verifies full Rattle logic and standard library compatibility after tightening elaborator rules
