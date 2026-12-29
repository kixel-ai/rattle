# [M] Make &mut .new unrepresentable in pre-state contracts by splitting pre/post value types

## Goal

Eliminate vacuous contracts caused by referencing a `&mut` or `&pin mut` parameter's `.new` (end-of-borrow prophecy) value in preconditions, invariants, or pre-state clauses—not by patching text scanners, but by making `.new` unrepresentable in the AnTT type system for all pre-state positions (`requires`, `requires io`, `always io`, `total_if`, `panics_only_if`, `requires*`, `ensures*`, struct/closure invariants), and deleting the bypassable text heuristic in [`rattle/compiler/proving/descriptions/src/clauses/misread.rt`](/rattle/compiler/proving/descriptions/src/clauses/misread.rt).

Non-goals: changing post-state `ensures` / `ensures io` prophecy semantics (`x.old` and `x.new` remain available in postconditions), adding opt-in weak-contract warnings (owned by [`/quest/m2/weak-contract-lints-and-json-cli.md`](/quest/m2/weak-contract-lints-and-json-cli.md)), or changing struct existential invariant bundling.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ split `&mut T` / `&pin mut T` contract value types into a `.old`-only pre-state carrier (`PreMut T`) for pre-state clauses and `{ old, new }` for post-state clauses, retiring the text scanner (rejected: adding more regex/token edge cases to `clauses/misread.rt`, which fundamentally cannot catch `let y = x in y.new`, `elim`, `specs/` helpers, or whole-reference `x ≡ y` equality).

- **Why the current check fails ([`rattle/compiler/proving/descriptions/src/clauses.rt`](/rattle/compiler/proving/descriptions/src/clauses.rt#L200-L217), [`clauses/misread.rt`](/rattle/compiler/proving/descriptions/src/clauses/misread.rt#L95-L169), [`misread.rt`](/rattle/compiler/proving/descriptions/src/clauses/misread.rt#L246-L289)):**
  - `refuse_last_values` is never run on general `spec { ... }`, closures (`statements/src/closures.rt`), struct ghost fields (`statements/src/data/invariants.rt`), or trait ghost members; `is_exclusive` omits `&pin mut`; `words_in` splits on `"--"` inside strings; `may_borrow` disables refusal whenever any struct has a field named `new`; and textual scanning cannot catch `let` aliasing, `( x ).new`, `specs/` helper calls, or whole-reference `x ≡ y`.
- **Pre-state vs. post-state `&mut` representation (`rattle/logic/`, [`rattle/compiler/proving/statements/src/functions.rt`](/rattle/compiler/proving/statements/src/functions.rt#L454-L471), `statements/src/closures.rt`, `descriptions/`, `goals/`):**
  - Introduce a pre-state record type (e.g., `PreMut T` with a single `.old : T` field, preserving existing `x.old` syntax in all valid preconditions) alongside the full post-state prophecy record `{ old : T, new : T }`.
  - Bind `&mut T` and `&pin mut T` parameters in pre-state positions (`requires`, `requires io`, `always io`, `total_if`, `panics_only_if`, `requires*`, `ensures*`, closure preconditions, and struct/trait pre-state contexts) at `PreMut T` (projecting `x` via `pre_mut` so the prophecy component is erased before the clause is typed), while binding `ensures` and `ensures io` at the full `{ old, new }` type.
  - Handle composite types containing `&mut` (tuples/structs holding mutable references) via a corresponding `PreValue` projection (or forbid prophecy-bearing composites in pre-state clauses until projected) so `x ≡ y` and `x.0.new` are equally unrepresentable.
  - Extend the same pre-state typing to `spec { λ run. ... }` triples' `allows`, `ends`, and `pre` lambdas so written `spec` preconditions cannot smuggle `.new` either.
  - Delete `refuse_last_values` / `refuse_last_value` and its ad-hoc string helpers in `clauses/misread.rt` once AnTT's type checker rejects all pre-state `.new` accesses directly.
- **Migration across `library/`, `compiler/`, and tests:**
  - Update any `specs/` helpers called from `requires` that took the full `Mut T` record (when they only read `.old`) to take `PreMut T` or `T`; update any `spec` lambdas or `proofs/` terms whose precondition binder type changes from `Mut` to `PreMut`.
- **Verification & bootstrap:**
  - Add negative prover tests confirming all 7 previously bypassing forms (`spec`, closure precondition, `&pin mut`, `let y = x in y.new`, `( x ).new`, `x ≡ y` on `&mut`, struct with `.new` field, and `--` inside a string before `x.new`) fail type-checking in AnTT with clear errors, while existing valid `x.old` preconditions and `x.new` postconditions prove cleanly.
  - Update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md) and [`rattle/compiler/proving/statements/README.md`](/rattle/compiler/proving/statements/README.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling contract-soundness quest (PR `#46`)
- [Map empty enums to ⊥ and reject vacuous equality on opaque interior-mutable types](/quest/m2/opaque-contract-values-and-empty-enums.md) - sibling type-level contract anti-misuse quest
- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - complementary opt-in weak-contract linter (PR `#52`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
