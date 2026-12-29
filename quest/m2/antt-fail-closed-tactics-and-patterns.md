# [M] Refuse silent data witness fabrication, catch-all pattern typos, and axiom smuggling in AnTT

## Goal

Eliminate silent-acceptance specification footguns in AnTT's tactics, pattern binder, and elaborator: refuse `grind`/`grind_qf`/`search`/`assumption` when solving data-bearing (`Type 0` / non-subsingleton / stuck) goals unless an explicit witness-synthesis tactic is used, turn catch-all non-constructor pattern-typo warnings into hard scope errors (including inside tactic blocks and Rattle `project.folders`), report axioms smuggled through `ruleset` / `pub use` (`E181`), poison instance resolution on refused or limit-stopped instances (`E297`), and close the remaining high-impact tactic/scoping soundness rows (`E179`, `E300`, `R13`/`R106`/`R139`, `R135`).

Non-goals: duplicating PR `#48` (explicit terms in/beneath axioms `C116`/`E280`/`E291`/`E273`), PR `#46` (`N3` and reading rows `E172`–`E307`), or PR `#50` (tactic arithmetic extensions, refusal formatting, and LSP).

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ make data-witness fabrication in `grind`/`search`/`assumption` and non-constructor catch-all pattern variables hard errors (with an explicit opt-in `choose` tactic for deliberate witness synthesis), and close `E181`/`E297`/`E179`/`E300`/`R13`/`R106`/`R139`/`R135` in the same elaborator/tactics pass (rejected: keeping stderr `note:` warnings that exit 0 and vanish behind tactics/holes; restricting data-witness rejection only to `axiom` statements while leaving `specs/`/`abbrev` silently fabricating values).

- **Refuse silent data witness fabrication in `grind`, `grind_qf`, `search`, and `assumption` ([`antt/crates/antt-tactics/src/grind/courses.rs`](/antt/crates/antt-tactics/src/grind/courses.rs#L601-L637), [`plain.rs`](/antt/crates/antt-tactics/src/grind/plain.rs#L117-L120), [`witness.rs`](/antt/crates/antt-tactics/src/grind/witness.rs#L575-L635), [`search/course.rs`](/antt/crates/antt-tactics/src/search/course.rs#L489-L555), [`assumption.rs`](/antt/crates/antt-tactics/src/assumption.rs#L219-L235)):**
  - Today `grind`, `grind_qf`, `search`, and `assumption` silently fabricate arbitrary `Type 0` witnesses (`0`, `false`, first matching field) with exit 0 (emitting only a `note:` when `read_by_others || unfoldable`, and nothing in ordinary definitions), and `asks_for_no_value` (`plain.rs:117-120`) misclassifies ANY stuck `View::App`, `View::Elim`, or applied `View::Rigid` as `Is::NoValue` (closing open rows `E39`, `E107`, `E301`, `R98`, `R105`, `R112`, `R132`).
  - Refuse any goal not proven propositionally unique / subsingleton (`is_a_statement_at_sight` / `hProp`), treating stuck `View::App`/`View::Elim`/`View::Rigid` conservatively as potentially data-bearing.
  - Add an explicit opt-in witness tactic (e.g., `choose` / `witness`) for deliberate data synthesis and migrate any existing legitimate data-inhabiting calls in `antt/lib`, `antt/port`, `rattle/logic`, and `rattle/library`.
- **Fail closed on catch-all non-constructor pattern variables ([`antt/crates/antt-elab/src/scope/binding.rs`](/antt/crates/antt-elab/src/scope/binding.rs#L29-L219), [`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L394), [`check.rs`](/rattle/compiler/antt-facade/src/check.rs#L519)):**
  - Today an unimported/misspelled constructor or defined constant in a pattern silently binds a catch-all variable matching every value; warnings are non-fatal (exit 0), skip `< 4`-char names (`binding.rs:141`), vanish completely whenever ANY tactic or hole appears later in the group (`:175-184`), miss `pattern abbrev` in `mod` blocks (`E30`), and are bypassed in `antt-facade` for all on-disk `project.folders` (`check.rs:394, 519`).
  - Promote names that hide an in-scope/imported constructor, `pattern abbrev` (including inside `mod` blocks per `E30`), or defined constant—or closely match a constructor name (including `< 4`-char constructors like `Nil`, `Suc`, `Err`, `Top`, removing the `< 4`-char skip and the tactic/hole suppression at `binding.rs:175-184`)—to hard scope errors, and enforce `is_refused(note)` across `project.folders` in `antt-facade`. Keep `binding.rs:113`'s single-letter variable exemption and do **not** reject ordinary named-but-unused clause arguments (which occur in 10,000+ existing proof clauses like `beyond [] k h = refl`).
- **Close axiom-smuggling, instance-coherence, visibility, and tactic-limit soundness rows (`E181`, `E297`, `E179`, `E300`, `R13`/`R106`/`R139`, `R135`):**
  - **`E181` ([`antt/crates/antt-elab/src/session/rests.rs`](/antt/crates/antt-elab/src/session/rests.rs#L823)):** Track transitive axiom dependencies on `KernelRef::Set` (`ruleset` definitions and `pub use`) so modules cannot declare or re-export a ruleset containing unaccepted axioms while reporting 0 axioms.
  - **`E297`:** Poison typeclass instance resolution for any class/head that has a refused or limit-stopped instance in scope, preventing downstream modules from silently accepting with a fallback instance.
  - **`E179`:** Enforce module visibility on record projections inside `rw`/`grind` normalizers/reconstructors so tactics cannot access private record fields across module boundaries.
  - **`E300`:** Disambiguate universe level binders on `mod X ... where` lines (e.g., requiring explicit `level {ℓ}` or typed `{h : P}`) so omitting `: P` on an implicit hypothesis can never silently parse as a level parameter and drop an axiom's precondition.
  - **`R13`/`R106`/`R139` & `R135`:** Replace the hard 64-hypothesis `u64` bitmask truncation cliff in `search`/`grind` with a dynamic bitset (or explicit `ResourceLimit` error past 64), and verify structural equality on 64-bit tactic memo hits instead of trusting hash equality alone.
- **Verification & bootstrap:**
  - Add surface negative fixtures under `antt/fixtures/surface/reject/` and unit tests for every closed class (data witness in `grind`/`search`/`assumption` including stuck type family, misspelled/unimported short constructor with tactic in body, axiom smuggled via `pub ruleset`, limit-stopped instance fallback, private field access via `rw`/`grind`, `mod M {h} where` ambiguity, and >64 hypotheses).
  - Update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) for all closed rows.
  - Run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`), rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (byte-identical stages 4 and 5 on `x86_64-linux`), and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - open PR `#48` closes explicit-axiom soundness
- [Upgrade AnTT tactics, refusal diagnostics, core lemmas, macOS limits, and LSP](/quest/m2/antt-tactics-and-refusal-ergonomics.md) - open PR `#50` upgrades tactic capabilities and refusal diagnostics
- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - open PR `#46` closes Rattle contract patterns (`KD-007`/`KD-008`) and reading rows

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `rattle/logic`, `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
- aarch64 - verifies AnTT test suite and `bootstrap-static` portability
