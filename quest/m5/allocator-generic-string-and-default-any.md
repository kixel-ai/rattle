# [M] Extend Any to default type arguments and add String<A: Allocator = Global>

## Goal

Extend Rattle's logic `Any` predicate to cover parameterized types at their default type arguments (`String<Global>` stays `Any` in proofs so `downcast_ref::<String>()`, `std::panic::panic_any`, `std::rt::panic`, and [`dyns/texts`](/rattle/compiler/proving/proof-terms/tests/examples/dyns/texts) preserve their contracts), and parameterize `String<A: Allocator = Global>` with `new_in`, `with_capacity_in`, and `try_with_capacity_in` while keeping unparameterized callers source-compatible and `size_of::<String>()` unchanged.

Non-goals: parameterizing `HashMap`, `HashSet`, `BTreeMap`, and `BTreeSet` by `A: Allocator` (split into independent sibling [`/quest/m5/allocator-generic-maps-and-sets.md`](/quest/m5/allocator-generic-maps-and-sets.md)), changing `HashMap`'s two-allocation layout (owned by [`/quest/m5/hashmap-single-alloc.md`](/quest/m5/hashmap-single-alloc.md)), or adding unproved Rust-dialect shims.

## Plan

Decided 2026-12-30 (maintainer, `/quest-plan` 24h audit): ✅ split PR `#34`'s remaining `[L]` rollover (`seeded-build-hasher-and-fallible-collections.md`) into two independently landable `[M]` `m4` quests — this logic + `String<A>` quest and [`/quest/m5/allocator-generic-maps-and-sets.md`](/quest/m5/allocator-generic-maps-and-sets.md) — since PR `#34` already landed all urgent `m1` seeded-hasher and fallible `try_*` unblocks (rejected: keeping an unsplit `[L]` rollover at the top of `m1`; keeping both in `m1`).

- **Extend `Any` in logic and `core` for types at default type arguments:**
  - Today a proof has `T: Any` only for a scalar other than `char`, `&'static str`, and a type with no parameters. Equal `TypeId`s show only that the MIR types match, so `plain_name` in [`rattle/logic/descriptions/src/Generics/Any.antt`](/rattle/logic/descriptions/src/Generics/Any.antt) must give the unique name for each `Any` type; `String<Global>`'s name carries `Global`'s `Allocator` evidence, which its MIR type omits.
  - Extend `plain_name` and the logic lemmas plus the hand proofs in [`rattle/library/core/proofs/Unsafe/Any.antt`](/rattle/library/core/proofs/Unsafe/Any.antt) so `String<Global>` (and any similarly default-instantiated type) remains `Any` cleanly with zero new axioms.
- **Parameterize `String<A: Allocator = Global>` (building on PR `#34`'s draft commit `cb3145604`):**
  - PR `#34`'s history contains a draft of `String<A>` at `cb3145604` whose string proofs pass a trial. It states a type's first value at its defaults ([`rattle/compiler/proving/goals/src/shapes.rt`](/rattle/compiler/proving/goals/src/shapes.rt)) because `String::new()` in a `static` is owned only for a known allocator.
  - Finish the remaining overflow goal on indexing from that draft, and give `String<A>`'s `deref`, comparisons, `capacity`, and `make_ascii_*` exact `limited_to (λ _ _. no_effects)` contracts (matching its getters) so callers banning heap aborts keep their proofs.
  - Add `new_in`, `with_capacity_in`, and `try_with_capacity_in` (requiring `A: Copy` where a second buffer is allocated, matching `Vec<T, A>`), and remove `String` from the list of non-allocator-generic types in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md).
- **Tests, bootstrap & verification:**
  - Verify `size_of::<String>()` is unchanged, test `String<A>` with a custom/arena allocator including OOM exhaustion, and verify `downcast_ref::<String>()`, `panic_any`, and [`dyns/texts`](/rattle/compiler/proving/proof-terms/tests/examples/dyns/texts).
  - Because `rattle/logic/`, `compiler/`, and `library/{core,std}` change, rebuild `rattle/build/rattle` via seeded `./bootstrap.sh <seed>` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test --tier gate` (`reference-check`, `rattle-proofs`: `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms or `unproved` modules.

## Related

- [Parameterize HashMap, HashSet, BTreeMap, and BTreeSet by A: Allocator](/quest/m5/allocator-generic-maps-and-sets.md) - parallel `[M]` sibling split from PR `#34`'s rollover
- [Prove stdlib Any/downcast unproved modules and ban unproved in //library](/quest/m3/prove-stdlib-any-downcast-and-ban-unproved.md) - sibling `Any` / `downcast` proof quest in `m3`

## Hosts

- linux
- x86_64 - changes `rattle/logic/`, `compiler/`, and `library/{core,std}`, rebuilds `rattle/build/rattle`, and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
