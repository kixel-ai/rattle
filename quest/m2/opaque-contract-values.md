# [M] Reject vacuous equality on opaque interior-mutable and identityless types

## Goal

Eliminate vacuous contract equality caused by opaque interior-mutable and identityless types (`Cell`, `RefCell`, `OnceCell`, `Atomic`, `Mutex<_, Unleveled>`, `RwLock`, `OnceLock`, `LazyCell`, `LazyLock`, `TakeOnce`, `Weak`, `Waker`, `ExternFn`, `dyn` guards) collapsing to `Unit`/`⊤` in Rattle's logic: give them a distinct inhabited nominal `Opaque` value carrier and reject `≡`/`≢` over any type containing `Opaque` structurally across all crates and both operands.

Non-goals: changing variantless enums (`Meaning::Empty`, such as `core::convert::Infallible`, which stay `⊤` so total `Reader A = Model → A` in [`rattle/logic/descriptions/src/Reader.antt`](/rattle/logic/descriptions/src/Reader.antt#L14) and meaningful contracts like `result ≡ Ok x` on `Result<T, Infallible>` in [`rattle/library/core/src/convert/fallible.rt:126`](/rattle/library/core/src/convert/fallible.rt#L126) and [`rattle/library/std/src/string.rt:364`](/rattle/library/std/src/string.rt#L364) keep proving cleanly), adding ghost identity/pointer-address models to interior-mutable types, modifying `KeyedCell`/`KeyedMutex` keyed models, or overlapping PR `#52`'s opt-in `--weak-contracts` warning linter.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ introduce an inhabited nominal `Opaque` value carrier strictly for opaque interior-mutable and identityless types, rejecting `≡`/`≢` over any type containing `Opaque` structurally across all contracts while leaving `Meaning::Empty` as `⊤` (rejected: mapping `Meaning::Empty` to `⊥`, which breaks total `Reader A = Model → A` in `reading.rt:91`; mapping `Meaning::Empty` to `Opaque`, which would break valid `result ≡ Ok x` contracts on `Result<T, Infallible>` while adding no safety since empty enums have no runtime values; expanding `prover/src/theorem/misread.rt`'s text-based foreign-only RHS path check; leaving `Cell`/`Atomic` as `Unit` with prose warnings only).

- **Nominal `Opaque` carrier & structural equality rejection (`rattle/logic/`, [`rattle/library/core/src/cell/plain_cell.rt`](/rattle/library/core/src/cell/plain_cell.rt#L17-L22), [`rattle/library/core/src/sync/atomic/plain.rt`](/rattle/library/core/src/sync/atomic/plain.rt#L30-L34), [`rattle/library/std/src/sync/mutex.rt`](/rattle/library/std/src/sync/mutex.rt#L27-L45), [`rattle/compiler/proving/prover/src/theorem/misread.rt`](/rattle/compiler/proving/prover/src/theorem/misread.rt#L134-L254)):**
  - Today `Cell`, `RefCell`, `OnceCell`, `Atomic*`, `Mutex<T, Unleveled>`, `RwLock`, `OnceLock`, `LazyCell`, `LazyLock`, `TakeOnce`, `Weak`, `Waker`, `ExternFn`, and `dyn` guards collapse to `Unit`/`⊤`, so `ensures { result ≡ a }` proves `tt ≡ tt` even when returning a completely different instance `b`. Meanwhile `misread.rt::empty_comparison` runs only on foreign axioms, inspects only the RHS of `≡`/`≢`, and matches only `core::cell::`/`core::sync::`.
  - Define an inhabited nominal `Opaque` value carrier in `rattle/logic/` (distinct from `Unit`, keeping total `Reader` definitions intact) and update `Owns::Value` on interior-mutable and identityless stdlib/core types (and `ExternFn` / `dyn` guards) to use `Opaque` (while keeping `Mutex<T, Leveled>` carrying its lock level and leaving `Meaning::Empty` unchanged as `⊤`).
  - Add a fail-closed structural check in contract elaboration / checking that rejects any `≡` or `≢` whose elaborated type parameter contains `Opaque` (whether directly, inside a struct/tuple/Option, on LHS or RHS, in ordinary crates or foreign axioms), replacing `misread.rt::empty_comparison`'s fragile text heuristic.
- **Migration across `library/` and `compiler/`:**
  - Update any existing library or compiler specs that incidentally equate whole structs containing an opaque field (e.g., `Cell`/`Mutex`/`Atomic`) to project and equate only the meaningful non-opaque fields (which makes those contracts strictly clearer and non-vacuous).
- **Verification & bootstrap:**
  - Add prover tests verifying: `ensures { result ≡ a }`, `a ≡ result`, and `Some a ≡ Some b` on `Cell`, `RefCell`, `AtomicU32`, `Mutex<u8>`, `RwLock<u8>`, `Weak<u8>`, and `Waker` (in both ordinary functions and `extern "C"` imports) are rejected with clear diagnostics; `Result<T, Infallible>` (`result ≡ Ok x`) continues proving cleanly; and legitimate unit-type `() ≡ ()` and non-opaque field projections continue to prove.
  - Update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` contract-soundness quest (PR `#46`)
- [Make &mut .new unrepresentable in pre-state contracts by splitting pre/post value types](/quest/m2/unrepresentable-prestate-mut-new.md) - sibling type-level contract anti-misuse quest
- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - complementary opt-in weak-contract linter (PR `#52`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
