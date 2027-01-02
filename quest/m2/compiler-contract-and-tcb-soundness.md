# [M] Close compiler contract-pattern, lifetime, and AnTT reading soundness holes

## Goal

Close the highest-severity compiler and AnTT soundness bugs uncovered and fixed in community forks after `3237c1496`: unchecked contract patterns (`KD-007`/`KD-008`), named-impl lifetime leakage into associated types (dangling references), `DerefMove` outside the library, `builtin #` trailing tokens, 13+ field tuple `Default`, open F-class row `N3` (host native extension shadowing AnTT built-in names), and the open AnTT elaborator reading/scoping rows closed in community forks (`E172`, `E190`, `E214`, `E269`, `E278`, `E281`, `E288`, `E302`, `R89`, `R101`, `R111`, `R131`, plus `rattlelang/rattle#144`'s `E307` glob-field shadowing case), each backed by negative regression tests and full compiler/library re-proving.

Non-goals: duplicating the open `F`-class cache bugs (`C93`, `C104`, `C117`, `C125`) owned by [the cache soundness fixes](https://github.com/kixel-ai/rattle/pull/45) or `E291`/`C116`/`E273` and `E280`'s axiom-boundary fallback owned by [`/quest/m2/antt-elaborator-axiom-soundness.md`](/quest/m2/antt-elaborator-axiom-soundness.md), or changing Rust-dialect (`.rs`) behavior.

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ close community-identified compiler and AnTT reading soundness defects in `m2` alongside our existing `F`-class soundness quests.

- **Unchecked contract patterns (`KD-007` & `KD-008`, [`rattle/compiler/antt-facade/src/replay/terms.rs`](/rattle/compiler/antt-facade/src/replay/terms.rs), [`rattle/compiler/antt-facade/src/positions.rs`](/rattle/compiler/antt-facade/src/positions.rs)):**
  - Refuse constants, literals, Rust/enum paths, and macro `$name` placeholders inside contract `elim` (`↦`), `let`, `λ`, and `do` destructuring patterns so they can never silently bind fresh wildcards matching every value (references: [`anthropics/rattle#1712`](https://github.com/anthropics/rattle/issues/1712), [`anthropics/rattle#1666`](https://github.com/anthropics/rattle/pull/1666), [`rattle-foundation/rattle#191`](https://github.com/rattle-foundation/rattle/issues/191), and `rattlex-org/rattlex`'s `KD-008` reproducers).
  - Add negative regression tests covering `elim`, `let`, `λ`, and `do` patterns while confirming valid constructors in scope still match.
- **Compiler type/trait/frontend soundness fixes (`rattle/compiler/{traits,resolve,syntax,typeck}/`, `rattle/library/core/`):**
  - Prevent lifetimes on a named `impl` from deciding an associated type (closes dangling-reference soundness hole per [`rattle-foundation/rattle#191`](https://github.com/rattle-foundation/rattle/issues/191)).
  - Refuse `impl DerefMove` outside `library/` for any self type, refuse trailing tokens after the path in `builtin # NAME`, and remove `Default` on tuples of more than 12 fields (per `rattle-foundation/rattle` / `rattlex-org/rattlex#31`).
  - Also check `typeck`: refuse types with custom `nth`/`nth_back` coercing to `dyn Iterator`/`dyn DoubleEndedIterator` where the wrong method would run.
- **Open F-class row `N3` (host extension shadowing, [`antt/docs/soundness-record.md:281`](/antt/docs/soundness-record.md#L281)):**
  - Port the `openrattleorg/rattle` / `rattle-foundation/rattle` fix refusing a host's own extension registered under one of AnTT's built-in extension names so it cannot bind to the new kernel's operations by number and admit a false statement.
- **AnTT elaborator reading/scoping rows (open here, closed in community forks; `antt/crates/antt-elab/`):**
  - Port verified Apache-2.0 fixes and regression fixtures for the standing `E280` member rows listed at [`antt/docs/soundness-record.md:21`](/antt/docs/soundness-record.md#L21) (`E172` fixity clashes before import dedup, `E190` record vs parameterized module clash, `E269` co-named type/module operator reading, `E302` `package` keyword vs escaped block, `R89` mutual-block fixity for late-brought operators, `R101`/`R111`/`R131` `use`/glob scoping) plus additional reading rows `E214` (ruleset closed args after block), `E278`/`E281` (lent-path/glob shadowing), `E288` (module below nested project file), and the unnumbered case `rattlelang/rattle` tracks as `E307` ([`rattlelang/rattle#144`](https://github.com/rattlelang/rattle/pull/144): `open ... use *` lending a record field above a later named block, `open`, or `use` declaration that shadows it). Sources: [`rattlelang/rattle`](https://github.com/rattlelang/rattle), `openrattleorg/rattle`, `rattle-foundation/rattle`, and `cfigueiroa/guizo`.
  - Scope ordering with [`/quest/m2/antt-elaborator-axiom-soundness.md`](/quest/m2/antt-elaborator-axiom-soundness.md) and [`/quest/m2/antt-barred-operators-and-soundness-wave2.md`](/quest/m2/antt-barred-operators-and-soundness-wave2.md): this quest closes `E281` and the standing `E280` member rows above, `antt-elaborator-axiom-soundness.md` closes `E280`'s axiom-boundary fallback, and `antt-barred-operators-and-soundness-wave2.md` closes the general barred-operator mechanism across all modules; mark the top-level `E280` class fully closed in [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) only once all three quests have landed (and record `N3` and any newly added row entry such as `E307`).
- **Provenance & verification:**
  - Record Apache-2.0 provenance (source repo, PR/commit SHA, author) for any ported patches.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Run `quest test` (`antt-tests`, `bootstrap-static`, `reference-check`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](https://github.com/kixel-ai/rattle/pull/45) - sibling `m2` cache soundness quest
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - sibling `m2` axiom/elaborator soundness quest
- [Harden AnTT deserialization, dependencies, symlink errors, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - sibling `m2` wire/security hardening quest

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and runs `//compiler:proved` and `//compiler:verdicts`
