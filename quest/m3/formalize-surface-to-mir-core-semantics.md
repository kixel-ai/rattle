# [M] Phase 1: Formalize core native-Rattle surface-to-typed-body elaboration semantics

## Goal

Start executing [`VISION.md`](/VISION.md)'s *"Formalize surface-to-MIR semantics"* bold bet once [`/quest/m3/delete-rust-dialect-and-lang-rust.md`](/quest/m3/delete-rust-dialect-and-lang-rust.md) removes `#![dialect(Rust)]`: close the real unformalized gap identified in [`rattle/compiler/body/README.md`](/rattle/compiler/body/README.md) (*"No spec here says how source becomes a body"*, while typed-body-to-MIR lowering is already specified in [`rattle/compiler/body/specs/Lowering.antt`](/rattle/compiler/body/specs/Lowering.antt) and proved via `ensures lowers` in [`rattle/compiler/lower/src/emitter.rt:78`](/rattle/compiler/lower/src/emitter.rt#L78)) by formally specifying core native-`.rt` elaboration from typechecked surface AST into typed bodies ([`rattle/compiler/body/specs/{Syntax,Meaning,Moves}.antt`](/rattle/compiler/body/specs/Syntax.antt)) and proving or translation-validating the core passes of [`rattle/compiler/elaborate/src/`](/rattle/compiler/elaborate/src/) against it, so *"the frontend silently miscompiles some programs"* ([`rattle/docs/THREAT_MODEL.md:63`](/rattle/docs/THREAT_MODEL.md#L63)) begins shrinking mechanically.

Non-goals: re-specifying or duplicating the already-proved typed-body-to-MIR lowering (`body/specs/Lowering.antt` + `compiler/lower/src/emitter.rt`), running before `#![dialect(Rust)]` deletion shrinks the frontend, verifying parsing/macro-expansion/name-resolution/typechecking/trait-selection in Phase 1 (follow-up quests close those earlier frontend stages), or introducing any new axioms.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit; retargeted at `compiler/elaborate` → `compiler/body` after round-1 review confirmed `body/specs/Lowering.antt` + `lower/src/emitter.rt:78` already prove typed-body-to-MIR lowering): ✅ seed the concrete Phase-1 surface-to-typed-body formalization quest in `m3`, gated via `## Required` on deleting `#![dialect(Rust)]` and landing the differential frontend oracle, targeting the actual unformalized elaboration seam (rejected: duplicating existing `Lowering.antt` contracts; leaving surface-to-MIR formalization untracked in prose only).

- **1. Specify core native-`.rt` surface-to-typed-body elaboration in AnTT (`rattle/compiler/elaborate/specs/`, extending `rattle/reference/src/Elaboration`):**
  - Build on [`rattle/compiler/body/specs/{Syntax,Meaning,Moves,Lowering}.antt`](/rattle/compiler/body/specs/Lowering.antt) (which already compose with `compiler/lower`'s proved `ensures lowers` contracts to give full MIR meaning!) to formally specify how typechecked native-`.rt` constructs elaborate into typed bodies:
    - Expression evaluation order, temporaries, places, reborrows, and two-phase borrows (`v.push(v.len())`),
    - Control flow (`if`, `match` decision trees and guard re-read rules, loops, `do .. finally`),
    - Explicit drop placement and drop-flag transitions (`Moves.antt`, partial moves, linear values),
    - Closure capture structs and direct function/method calls.
  - Validate the specification against the differential oracle corpus from [`/quest/m2/frontend-backend-differential-oracles-and-recheck.md`](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) (`rattle interpret` vs `rustc` `// twin:` cases).
- **2. Prove core elaboration conformance (or sound per-function translation validation) for `compiler/elaborate`:**
  - Attach non-vacuous contracts to the core elaboration functions in [`rattle/compiler/elaborate/src/{walk.rt,emit.rt,drops.rt,decisions.rt,place.rt,closures.rt}`](/rattle/compiler/elaborate/src/) establishing that emitted typed bodies satisfy the surface elaboration specification (composing end-to-end with `compiler/lower`'s existing `ensures lowers` proof down to MIR), or build a proved per-function elaboration validator checked alongside `//compiler:proved`.
  - Document the remaining trusted frontend stages explicitly (parsing, macro expansion, name resolution, typechecking, trait/method selection, and any unverified `elaborate` corners such as `derived.rt` / `closures.rt`) and outline follow-up `[M]` quests for each remaining stage.
- **3. Verification:**
  - Prove the new `elaborate` specifications and conformance proofs with zero new axioms, add negative regression tests where deliberate elaboration bugs (wrong evaluation order, dropped temporary, or bad match arm) fail loudly, update [`rattle/docs/THREAT_MODEL.md`](/rattle/docs/THREAT_MODEL.md) and [`rattle/compiler/body/README.md`](/rattle/compiler/body/README.md), and pass `quest test --tier gate`.

## Required

- [Delete Rust dialect and lang/rust from compiler, reference, and stdlib](/quest/m3/delete-rust-dialect-and-lang-rust.md) - removes `#![dialect(Rust)]` and `lang/rust` first so surface elaboration covers native `.rt` only
- [Add frontend/backend and x86-model differential oracles plus automated recheck.sh KERNEL=both](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) - provides the differential frontend test corpus validating surface elaboration against `rattle interpret` and `rustc`

## Related

- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - closes known frontend/borrowck soundness bugs ahead of formalization
- [Close const-eval UnsafeCell/repeat, long-pattern, and borrowck/dropck soundness holes](/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md) - closes known frontend pattern/const-eval miscompilations ahead of formalization

## Hosts

- linux
- x86_64 - proves `//compiler/elaborate/...`, `//compiler/body/...`, `//compiler:proved`, and `//compiler:verdicts`
