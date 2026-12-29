# [M] Reject vacuous equality on opaque interior-mutable types and nominal empty enums

## Goal

Eliminate vacuous contract equality caused by opaque interior-mutable/identityless types (`Cell`, `RefCell`, `OnceCell`, `Atomic`, `Mutex<_, Unleveled>`, `RwLock`, `OnceLock`, `LazyCell`, `LazyLock`, `TakeOnce`, `Weak`, `Waker`, `ExternFn`, `dyn` guards) and variantless enums (`Meaning::Empty`) collapsing to `Unit`/`⊤` in Rattle's logic: give them a distinct nominal `Opaque` value carrier (preserving total `Reader A = Model → A` with zero axioms) and reject `≡`/`≢` over any type containing `Opaque` structurally across all crates and both operands.

Non-goals: mapping `Meaning::Empty` to `⊥` or making `types.Void → ⊥` provable (which would require replacing total `Reader A = Model → A` in [`rattle/logic/descriptions/src/Reader.antt`](/rattle/logic/descriptions/src/Reader.antt#L14) and `define_reader` in [`rattle/compiler/proving/statements/src/data/reading.rt`](/rattle/compiler/proving/statements/src/data/reading.rt#L91) with partial/validity-guarded readers across the entire logic), adding ghost identity/pointer-address models to interior-mutable types, modifying `KeyedCell`/`KeyedMutex` keyed models, or overlapping PR `#52`'s opt-in `--weak-contracts` warning linter.

## Plan

Decided 2026-12-28 (afk, /quest-afk): ✅ introduce a nominal inhabited `Opaque` value carrier for interior-mutable/identityless types and variantless `Meaning::Empty` enums, rejecting `≡`/`≢` over any type containing `Opaque` structurally across all contracts while keeping `Reader A = Model → A` total (rejected: mapping `Meaning::Empty` to `⊥`, because `define_reader` generates a total `Model → A` reader for every type and `Model → ⊥` is unprovable without an axiom or an `[XL]` rewrite of `Reader.antt`; expanding `prover/src/theorem/misread.rt`'s text-based foreign-only RHS path check; leaving `Cell`/`Atomic` as `Unit` with prose warnings only).

- **Nominal `Opaque` carrier for `Meaning::Empty` & opaque interior-mutable/identityless types (`rattle/logic/`, [`rattle/compiler/proving/statements/src/data/values.rt`](/rattle/compiler/proving/statements/src/data/values.rt#L142-L157), [`reading.rt`](/rattle/compiler/proving/statements/src/data/reading.rt#L91), [`rattle/library/core/src/cell/plain_cell.rt`](/rattle/library/core/src/cell/plain_cell.rt#L17-L22), [`rattle/library/core/src/sync/atomic/plain.rt`](/rattle/library/core/src/sync/atomic/plain.rt#L30-L34), [`rattle/library/std/src/sync/mutex.rt`](/rattle/library/std/src/sync/mutex.rt#L27-L45), [`rattle/compiler/proving/prover/src/theorem/misread.rt`](/rattle/compiler/proving/prover/src/theorem/misread.rt#L134-L254)):**
  - Today `Cell`, `RefCell`, `OnceCell`, `Atomic*`, `Mutex<T, Unleveled>`, `RwLock`, `OnceLock`, `LazyCell`, `LazyLock`, `TakeOnce`, `Weak`, `Waker`, `ExternFn`, `dyn` guards, and `Meaning::Empty` enums collapse to `Unit`/`⊤`, so `ensures { result ≡ a }` proves `tt ≡ tt` even when returning a completely different instance `b`. Meanwhile `misread.rt::empty_comparison` runs only on foreign axioms, inspects only the RHS of `≡`/`≢`, and matches only `core::cell::`/`core::sync::`.
  - Define an inhabited nominal `Opaque` value carrier in `rattle/logic/` (distinct from `Unit`, with a canonical inhabitant so `Reader Opaque = Model → Opaque` in `reading.rt:91` remains total with zero axioms), map `Meaning::Empty` to `Opaque` (keeping explicit marker models on `Leveled`/`Unleveled` where lock-level tracking applies), and update `Owns::Value` on interior-mutable and identityless stdlib/core types (and `ExternFn` / `dyn` guards) to use `Opaque`.
  - Add a fail-closed structural check in contract elaboration / checking that rejects any `≡` or `≢` whose elaborated type parameter contains `Opaque` (whether directly, inside a struct/tuple/Option, on LHS or RHS, in ordinary crates or foreign axioms), replacing `misread.rt::empty_comparison`'s fragile text heuristic.
- **Migration across `library/` and `compiler/`:**
  - Update any existing library or compiler specs that incidentally equate whole structs containing an opaque field (e.g., `Cell`/`Mutex`/`Atomic`) to project and equate only the meaningful non-opaque fields (which makes those contracts strictly clearer and non-vacuous).
- **Verification & bootstrap:**
  - Add prover tests verifying: `ensures { result ≡ a }`, `a ≡ result`, and `Some a ≡ Some b` on `Cell`, `RefCell`, `AtomicU32`, `Mutex<u8>`, `RwLock<u8>`, `Weak<u8>`, `Waker`, and variantless enums (in both ordinary functions and `extern "C"` imports) are rejected with clear diagnostics; `core::convert::Infallible` and `Result<T, Infallible>` continue to generate total readers and prove cleanly; and legitimate unit-type `() ≡ ()` and non-opaque field projections continue to prove.
  - Update [`rattle/docs/THREAT_MODEL_DETAILS.md`](/rattle/docs/THREAT_MODEL_DETAILS.md).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.

## Related

- [Close compiler contract-pattern, lifetime, and AnTT reading soundness holes](/quest/m2/compiler-contract-and-tcb-soundness.md) - sibling `m2` contract-soundness quest (PR `#46`)
- [Make &mut .new unrepresentable in pre-state contracts by splitting pre/post value types](/quest/m2/unrepresentable-prestate-mut-new.md) - sibling type-level contract anti-misuse quest
- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - complementary opt-in weak-contract linter (PR `#52`)

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle` and proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` require x86-64 Linux
