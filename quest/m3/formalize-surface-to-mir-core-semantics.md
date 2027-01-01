# [M] Phase 1: Formalize core native-Rattle surface-to-MIR semantics and lowering specification

## Goal

Start executing [`VISION.md`](/VISION.md)'s *"Formalize surface-to-MIR semantics"* bold bet once [`/quest/m3/delete-rust-dialect-and-lang-rust.md`](/quest/m3/delete-rust-dialect-and-lang-rust.md) removes `#![dialect(Rust)]`: define a formal AnTT specification of core native-`.rt` elaborated surface semantics (expressions, control flow, pattern matching, locals/places, drops, and function calls) and prove or translation-validate the core lowering passes in [`rattle/compiler/lower/src/`](/rattle/compiler/lower/src/) against [`rattle/logic/semantics/`](/rattle/logic/semantics/) so *"the frontend silently miscompiles some programs"* ([`rattle/docs/THREAT_MODEL.md:63`](/rattle/docs/THREAT_MODEL.md#L63)) stops being a permanent TCB assumption.

Non-goals: running before `#![dialect(Rust)]` deletion shrinks the frontend, formally verifying every macro/proc-expansion/trait-resolution pass in Phase 1 (follow-up quests build atop this core surface-to-MIR specification), or introducing any new axioms.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ seed the concrete Phase-1 surface-to-MIR formalization quest in `m3`, gated via `## Required` on deleting `#![dialect(Rust)]` and landing the differential frontend oracle, so this explicit [`VISION.md`](/VISION.md) pillar has a real, scoped, verifiable entry point (rejected: leaving surface-to-MIR formalization untracked in prose only).

- **1. Specify elaborated native-`.rt` core semantics in AnTT (`rattle/compiler/lower/specs/` / `rattle/logic/surface/`):**
  - Define a concise big-step/small-step operational semantics in AnTT for the post-typeck/post-elaboration native-`.rt` core IR consumed by [`rattle/compiler/lower/src/emitter.rt`](/rattle/compiler/lower/src/emitter.rt) and [`rattle/compiler/lower/src/item.rt`](/rattle/compiler/lower/src/item.rt) (covering scalar/aggregate values, places, borrows, `if`/`match`/loops, short-circuiting boolean ops, explicit drops, and direct calls).
  - Verify the semantics against the differential oracle corpus from [`/quest/m2/frontend-backend-differential-oracles-and-recheck.md`](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) to ensure zero semantic mismatches against `rattle interpret` and `rustc` (`// twin:`).
- **2. Prove core lowering refinement (or sound per-function translation validation) for `compiler/lower`:**
  - Attach non-vacuous refinement contracts to the core expression/statement/place lowering functions in [`rattle/compiler/lower/src/emitter.rt`](/rattle/compiler/lower/src/emitter.rt) and [`rattle/compiler/lower/src/openings.rt`](/rattle/compiler/lower/src/openings.rt) showing that emitted MIR preserves the surface semantics of every lowered core construct (including evaluation order, overflow/panic points, pattern-match exhaustiveness/arms, and drop ordering), or build a proved per-function translation validator checked alongside `//compiler:proved`.
  - Document the remaining frontend TCB boundary (parsing, name resolution, typechecking, trait selection, macro expansion) and outline follow-up `[M]` quests to close each remaining frontend stage.
- **3. Verification:**
  - Prove the new `lower`/surface semantics specs and lowering refinement proofs with zero new axioms, add regression tests where deliberate lowering bugs fail the proof/validator loudly, update [`rattle/docs/THREAT_MODEL.md`](/rattle/docs/THREAT_MODEL.md), and pass `quest test --tier gate`.

## Required

- [Delete Rust dialect and lang/rust from compiler, reference, and stdlib](/quest/m3/delete-rust-dialect-and-lang-rust.md) - removes `#![dialect(Rust)]` and `lang/rust` first so surface semantics covers native `.rt` only
- [Add frontend/backend and x86-model differential oracles plus automated recheck.sh KERNEL=both](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) - provides the differential frontend test corpus validating surface semantics against `rattle interpret` and `rustc`

## Related

- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - closes known frontend/borrowck soundness bugs ahead of formalization
- [Close const-eval UnsafeCell/repeat, long-pattern, and borrowck/dropck soundness holes](/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md) - closes known frontend pattern/const-eval miscompilations ahead of formalization

## Hosts

- linux
- x86_64 - proves surface-to-MIR semantics, `//compiler/lower/...`, `//compiler:proved`, and `//compiler:verdicts`
