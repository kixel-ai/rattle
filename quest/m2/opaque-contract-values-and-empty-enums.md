# [M] Map empty enums to ⊥ and reject vacuous equality on opaque interior-mutable types

## Goal

Eliminate two silent contract vacuity classes in Rattle's logic representation: (1) map uninhabited enums (`Meaning::Empty`) to `⊥` instead of `⊤` so `types.Void → ⊥` holds and uninhabited-enum premises are never silently inhabited by `tt`, and (2) give opaque interior-mutable/identityless types (`Cell`, `RefCell`, `OnceCell`, `Atomic`, `Mutex<_, Unleveled>`, `RwLock`, `OnceLock`, `LazyCell`, `LazyLock`, `TakeOnce`, `Weak`, `Waker`, `ExternFn`, `dyn` guards) a distinct nominal `Opaque` value representation and reject `≡`/`≢` over any type containing `Opaque` structurally across all crates and both operands.

Non-goals: adding ghost identity/pointer-address models to interior-mutable types, modifying `KeyedCell`/`KeyedMutex` keyed models, or overlapping PR `#52`'s opt-in `--weak-contracts` warning linter.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ map `Meaning::Empty` to `⊥` (giving explicit unit/marker models only to intended marker enums like `Unleveled`) and introduce a nominal `Opaque` value type with structural `≡`/`≢` rejection across all contracts (rejected: expanding `prover/src/theorem/misread.rt`'s text-based foreign-only RHS path check, which misses normal crates, LHS paths, `std::sync::*`, `Weak`/`Waker`, and pattern variables; leaving `Cell`/`Atomic` as `Unit` with prose warnings only).

- **Uninhabited enums map to `⊥` ([`rattle/compiler/proving/statements/src/data/values.rt`](/rattle/compiler/proving/statements/src/data/values.rt#L142-L157)):**
  - Today `Meaning::Empty => Some("⊤")` makes every variantless enum (`enum Void {}`, `core::convert::Infallible`) inhabited by `tt` in clauses, inverting `types.Void → ⊥` and making `Result<T, Void>` clauses misleading.
  - Change `Meaning::Empty` to emit `⊥` (the empty type), and verify/give explicit `Owns`/`Model` definitions for marker-only zero-variant enums that intentionally carry unit/level state (such as `Unleveled` / `Leveled` in [`rattle/library/std/src/sync/mutex.rt`](/rattle/library/std/src/sync/mutex.rt#L27-L45)).
- **Nominal `Opaque` value type & structural equality rejection (`rattle/logic/`, [`rattle/library/core/src/cell/plain_cell.rt`](/rattle/library/core/src/cell/plain_cell.rt#L17-L22), [`rattle/library/core/src/sync/atomic/plain.rt`](/rattle/library/core/src/sync/atomic/plain.rt#L30-L34), [`rattle/library/std/src/sync/`](/rattle/library/std/src/sync/), [`rattle/compiler/proving/prover/src/theorem/misread.rt`](/rattle/compiler/proving/prover/src/theorem/misread.rt#L134-L254)):**
  - Today `Cell`, `RefCell`, `OnceCell`, `Atomic*`, `Mutex<T, Unleveled>`, `RwLock`, `OnceLock`, `LazyCell`, `LazyLock`, `TakeOnce`, `Weak`, `Waker`, `ExternFn`, and `dyn` guards collapse to `Unit`/`⊤`, so `ensures { result ≡ a }` proves `tt ≡ tt` even when returning a completely different instance `b`. Meanwhile `misread.rt::empty_comparison` runs only on foreign axioms, inspects only the RHS of `≡`/`≢`, and matches only `core::cell::`/`core::sync::`.
  - Define a nominal `Opaque` value carrier in `rattle/logic/` (distinct from `Unit`) and update `Owns::Value` on interior-mutable and identityless stdlib/core types (and `ExternFn` / `dyn` guards) to use `Opaque` (while keeping `Mutex<T, Leveled>` carrying its lock level).
  - Add a fail-closed structural check in contract elaboration / checking that rejects any `≡` or `≢` whose elaborated type parameter contains `Opaque` (whether directly, inside a struct/tuple/Option, on LHS or RHS, in ordinary crates or foreign axioms), replacing `misread.rt::empty_comparison`'s fragile text heuristic.
- **Migration across `library/` and `compiler/`:**
  - Update any existing library or compiler specs that incidentally equate whole structs containing an opaque field (e.g., `Cell`/`Mutex`/`Atomic`) to project and equate only the meaningful non-opaque fields (which makes those contracts strictly clearer and non-vacuous).
- **Verification & bootstrap:**
  - Add prover tests verifying: `fn unreachable(v: Void) ensures { ⊥ }` and `types.Void → ⊥` work cleanly; `ensures { result ≡ a }` and `a ≡ result` and `Some a ≡ Some b` on `Cell`, `RefCell`, `AtomicU32`, `Mutex<u8>`, `RwLock<u8>`, `Weak<u8>`, and `Waker` (in both ordinary functions and `extern "C"` imports) are rejected with clear diagnostics; and legitimate unit-type `() ≡ ()` and non-opaque field projections continue to prove.
  - Update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` contract-soundness quest (PR `#46`)
- [Make &mut .new unrepresentable in pre-state contracts by splitting pre/post value types](/quest/m2/unrepresentable-prestate-mut-new.md) - sibling type-level contract anti-misuse quest
- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - complementary opt-in weak-contract linter (PR `#52`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
