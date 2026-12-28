# [M] Close compiler contract-pattern, lifetime, and AnTT reading soundness holes

## Goal

Close the highest-severity compiler and AnTT soundness bugs uncovered by community forks after `3237c1496`: unchecked contract patterns (`KD-007`/`KD-008`), named-impl lifetime leakage into associated types (dangling references), `DerefMove` outside the library, `builtin #` trailing tokens, 13+ field tuple `Default`, and the remaining closed AnTT elaborator reading/scoping rows (`E172`, `E190`, `E214`, `E269`, `E278`, `E281`, `E288`, `E302`, `E307`, `R89`, `R101`, `R111`, `R131`, `N3`), each backed by negative regression tests and full compiler/library re-proving.

Non-goals: duplicating the open `F`-class cache bugs (`C93`, `C104`, `C117`, `C125`) or axiom-elaboration bugs (`E291`, `E280`, `C116`, `E273`) owned by sibling `m2` quests, or changing Rust-dialect (`.rs`) behavior.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ close community-identified compiler and AnTT reading soundness defects in `m2` alongside our existing `F`-class soundness quests.

- **Unchecked contract patterns (`KD-007` & `KD-008`, [`rattle/compiler/antt-facade/src/replay/terms.rs`](/rattle/compiler/antt-facade/src/replay/terms.rs), [`rattle/compiler/antt-facade/src/positions.rs`](/rattle/compiler/antt-facade/src/positions.rs)):**
  - Refuse constants, literals, Rust/enum paths, and macro `$name` placeholders inside contract `elim` (`↦`), `let`, `λ`, and `do` destructuring patterns so they can never silently bind fresh wildcards matching every value (references: [`anthropics/rattle#1712`](https://github.com/anthropics/rattle/issues/1712), [`#1666`](https://github.com/anthropics/rattle/pull/1666), [`rattle-foundation/rattle#191`](https://github.com/rattle-foundation/rattle/issues/191), and `rattlex-org/rattlex`'s `KD-008` reproducers).
  - Add negative regression tests covering `elim`, `let`, `λ`, and `do` patterns while confirming valid constructors in scope still match.
- **Compiler type/trait/frontend soundness fixes (`rattle/compiler/{traits,resolve,syntax,typeck}/`, `rattle/library/core/`):**
  - Prevent lifetimes on a named `impl` from deciding an associated type (closes dangling-reference soundness hole per [`rattle-foundation/rattle#191`](https://github.com/rattle-foundation/rattle/issues/191)).
  - Refuse `impl DerefMove` outside `library/` for any self type, refuse trailing tokens after the path in `builtin # NAME`, and remove `Default` on tuples of more than 12 fields (per `rattle-foundation` / `rattlex-org/rattlex` PR `#31`).
  - Also check `typeck`: refuse types with custom `nth`/`nth_back` coercing to `dyn Iterator`/`dyn DoubleEndedIterator` where the wrong method would run.
- **Closed AnTT elaborator reading/scoping rows (`antt/crates/antt-elab/`):**
  - Port verified Apache-2.0 fixes and regression fixtures for `E172` (fixity clashes before import dedup), `E190` (record vs parameterized module name clash), `E214` (ruleset closed args after block), `E269`/`E278`/`E281`/`E307` (co-named type/module/lent-path operator & name readings), `E288` (module below nested project file), `E302` (`package` keyword vs escaped block), `R89`/`R101`/`R111`/`R131` (`use`/glob/mutual-block scoping), and `N3` (host extension shadowing AnTT built-in names) from `rattlelang/rattle`, `openrattleorg/rattle`, `rattle-foundation/rattle`, and `cfigueiroa/guizo`.
  - Update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) for every row closed with a regression fixture.
- **Provenance & verification:**
  - Record Apache-2.0 provenance (source repo, PR/commit SHA, author) for any ported patches.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - sibling `m2` cache soundness quest
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - sibling `m2` axiom/elaborator soundness quest
- [Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - sibling `m2` wire/security hardening quest

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and runs `//compiler:proved` and `//compiler:verdicts`
