# [M] Add Element::update, reusable PCM algebras to core::algebra, and leveled KeyedMutex

## Goal

Turn `core::algebra` and `std::sync::KeyedMutex` into a complete, zero-axiom safe ghost-state toolkit for concurrent Rattle crates (`moq`, `klaw`, `snek`) with zero compiler or `rattle/logic/` changes: add `Element::update` plus reusable Iris-style PCM algebras (`AuthAdd`, `Frac`, `OneShot`, `MonoNat`, `Agree`, `Excl`, `GhostMap`) to `library/core`, add a `Leveled` variant (`KeyedMutex<T: HasKey, L = Unleveled>`) with `#[total]` `with` under `MayLock` to `library/std`, and add small ergonomic completions (`Seen<T>: Copy`, `KeyedCell::{get, set, take}`, `KeyedMutex::{into_inner, try_with}`).

Non-goals: changing `rattle/compiler/` or `rattle/logic/` (`stated_logic`), altering `Element`'s existing `Owns` encoding (`Composition = Model → Model`) or adding shared `&self` `lent` formulas (which would require revisiting `Owning.antt:47`), changing default `KeyedMutex<T>` away from `Unleveled`, or duplicating PR `#88`'s linear `LeveledMutexGuard` or `Opaque` carrier work.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ expand `core::algebra` with `Element::update` + reusable zero-axiom PCM algebras and add leveled `KeyedMutex<T, L = Unleveled>` in `m4` (zero compiler/logic edits; requires standard `./bootstrap.sh build/rattle` rebuild per `hash_compiler` with no bootstrap migration) so concurrent crates can express authoritative counters, fractional shares, latches, monotonic bounds, and ghost maps in safe Rattle instead of re-implementing ad-hoc `by_hand` `Owns` algebras (rejected: leaving `Halves` as the sole algebra in `core::algebra`; keeping `KeyedMutex` unusable in `#[total]` deadlock-free code).

- **Add `Element::update` in [`rattle/library/core/src/algebra.rt`](/rattle/library/core/src/algebra.rt#L18-L96) and [`rattle/library/core/proofs/Concurrency/Algebra.antt`](/rattle/library/core/proofs/Concurrency/Algebra.antt#L42-L115):**
  - Expose single-element frame-preserving update `Element::update(&mut self)` (and/or consuming `advance(self) -> Self`) whose `requires` states `MayBecome A-compose self.old self.new` (`(others) → Valid (compose self.old others) → Valid (compose self.new others)`), proved in ~25 lines of `by_hand` separation logic reusing `element_becomes` ([`rattle/logic/types/src/Rules/Algebras.antt`](/rattle/logic/types/src/Rules/Algebras.antt#L64)) — eliminating the dummy-unit `split() + drop()` workaround needed for single-owner updates.
- **Add zero-axiom reusable PCM algebras in `rattle/library/core/src/algebra/` (re-exported via `core::algebra` and `std::algebra`):**
  - Every new algebra is proved purely in safe Rattle + pure AnTT (`core/specs/Threads/Algebra/` + `core/proofs/Invariants/Algebra*.antt`) with zero `by_hand` separation-logic proofs and zero axioms:
    1. `AuthAdd` (authoritative `ℕ` sum + additive fragment shares: `new`, `add_fragment`, `inc`, `dec`, `agree_le`, `reclaim` — directly replacing ad-hoc `by_hand` `Share`/`Part` patterns like `tests/programs/counter/src/counters.rt`).
    2. `Frac` (dyadic/rational fractional shares `(q, Model)` generalizing `Halves` to arbitrary N-way `split`/`join` plus full-share mutation via `update`).
    3. `OneShot` (`Pending` → duplicable `Shot(Model)` with `shoot` and `agree` via `exchange`, modeling once-init/latch protocols in safe Rattle).
    4. `MonoNat` (authoritative monotonic `ℕ` + duplicable lower-bound witnesses `AtLeast(n)` with `advance` and `bound_le`).
    5. `Agree` (duplicable agreeing `Model` with `duplicate` and `agree`) and `Excl` (exclusive `Model` token with `update`).
    6. `GhostMap` (authoritative finite map `ℕ ⇀ Model` encoded over sorted `Model` association lists + per-key exclusive/agreeing fragments with `insert`, `update_key`, `remove`, `lookup_agrees`).
- **Add leveled `KeyedMutex` and `KeyedCell`/`Seen` ergonomic completions:**
  - Generalize [`rattle/library/std/src/sync/keyed_mutex.rt`](/rattle/library/std/src/sync/keyed_mutex.rt#L14) to `pub struct KeyedMutex<T: HasKey, L = Unleveled>` (keeping existing `KeyedMutex<T>` call sites source-compatible!) with `KeyedMutex::with_level`, `#[total]` `with` under `MayLock` for `L = Leveled`, plus `into_inner` and `try_with` (closure-only API preserved so guards can never leak key invariants — naturally compatible with PR `#88`'s linear `LeveledMutexGuard`).
  - Derive `Copy` on `Seen<T>` ([`rattle/library/core/src/cell/keyed_cell.rt`](/rattle/library/core/src/cell/keyed_cell.rt#L68-L98)) and add proved `KeyedCell::{get, set, take}` (`T: Copy`/`Default`) in `keyed_cell.rt`.
- **Tests, docs & verification:**
  - Add proof tests under `rattle/tests/programs/keyed/` exercising `Element::update`, each new PCM algebra (including a safe-Rattle authoritative concurrent counter with zero `by_hand` `Owns`), and a `#[total]` deadlock-free program using `KeyedMutex<T, Leveled>` + `GhostMap`/`OneShot`.
  - Update [`rattle/library/core/README.md`](/rattle/library/core/README.md), [`rattle/library/std/README.md`](/rattle/library/std/README.md), and `rattle/docs/REFERENCE.md`.
  - Because `hash_compiler()` in [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L77-L83) hashes `.rt` sources across `library/{core,os,access,global,alloc,heap,std}` (dependencies of `compiler/cli/rattle`), rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`; no special bootstrap migration is needed because pre-PR `rattle` compiles the additive stdlib modules directly).
  - Run `quest test` (`reference-check`, `rattle-proofs`) confirming `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` pass on `x86_64-linux` with zero new axioms.

## Related

- [Relax core::marker::Brand to support generic/lifetime args and per-call-site picks](/quest/m2/relax-brand-pick-apart-and-per-call-picks.md) - complementary ghost-state ergonomics
- [Add proved Condvar::wait_timeout and strengthen native core/alloc/std contracts](https://github.com/kixel-ai/rattle/pull/32) - merged PR `#32` stdlib contract additions
- [Make LeveledMutexGuard linear, fix Barrier wraparound, and harden Display/Debug contracts](/quest/m4/linear-leveled-locks-and-nonvacuous-fmt.md) - complementary linear `LeveledMutexGuard`
- [Reject vacuous equality on opaque interior-mutable and identityless types](/quest/m2/opaque-contract-values.md) - complementary `Opaque` carrier for plain `Cell`/`Mutex`

## Hosts

- linux
- x86_64 - proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
