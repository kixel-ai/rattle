# [M] Relax core::marker::Brand to support generic/lifetime args and per-call-site picks

## Goal

Remove two ergonomic cliffs on `core::marker::Brand` in [`rattle/compiler/proving/proof-terms/src/callees/ghosts.rt`](/rattle/compiler/proving/proof-terms/src/callees/ghosts.rt) with zero `stated_logic` changes: (1) allow `Brand` ghost-member picks to read settled values from generic and lifetime parameters via the existing `pick_apart` machinery (mirroring standalone `f-CALL-ghosts`), and (2) allow distinct per-call-site `Brand` picks within one function instead of collapsing all calls to a single entry—dogfooding directly on `rattle/tests/programs/keyed/bank/` (removing the `one_day` wrapper) and `rattle/compiler/proving/proof-terms/tests/examples/ghosts/`.

Non-goals: modifying `rattle/logic/` (`stated_logic`), relaxing the soundness invariant that `Brand` picks only apply to methodless ghost-only traits (`has_only_ghosts`), supporting undecoded-model / `Ends`-dependent picks (so rewriting `rattle/compiler/pool`'s `Snapshot` and `Now`—whose generic `T.decode` can depend on `Ends` and would fail the `-settled` goal—is out of scope), supporting `Brand` picks in `async fn`, or tackling Tier-2 call-site local reads / non-escaping `Brand`-keyed locals in the same PR.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ prioritize Tier-1 `Brand` relaxations (`pick_apart` for settled generic/lifetime args + per-call-site picks) in `m2` because they touch zero `stated_logic`, directly reuse existing `picks.rt` infrastructure, and eliminate wrapper functions like `one_day` in `tests/programs/keyed/bank/` and plain-parameter wrappers around `&[T]`/`&'a S` callers (rejected: leaving `Brand` restricted to plain parameters and single picks per function; bundling Tier-2 local-type substitution or undecoded-model `Brand` picks into the same PR).

- **Wire `pick_apart` into `choose_members` ([`rattle/compiler/proving/proof-terms/src/callees/ghosts.rt`](/rattle/compiler/proving/proof-terms/src/callees/ghosts.rt#L368-L448), [`rattle/compiler/proving/proof-terms/src/callees/calls/picks.rt`](/rattle/compiler/proving/proof-terms/src/callees/calls/picks.rt#L16-L87)):**
  - Today `prepare_call` (`ghosts.rt:389`) checks `self.is_picked_apart(&name)` so standalone `f-CALL-ghosts` can read all parameters (including generic type and lifetime parameters) alongside a `-settled` goal defaulting to `refl`, whereas `choose_members` (`ghosts.rt:424`) only calls `add_pick` (`plain_parameters`, `ghosts.rt:501`), refusing any argument whose type carries a lifetime or type parameter (even when the extracted value—such as a slice's length, an immutable reference's plain field, or a `&mut [u64]`'s `.old`—is `Ends`-independent).
  - Extend `choose_members` to check `is_picked_apart` for standalone `f-Brand-Trait` (or per-call `f-CALL-Brand-Trait`) declarations in `Invariants.antt`, supplying full parameters via `pick_apart` and emitting the matching `-settled` goal (defaulting to `refl`) while preserving existing `f-given` behavior for plain-parameter callers.
- **Support per-call-site `Brand` picks (`ghosts.rt:429`):**
  - Replace the function-wide early return `if terms.choice_for(&value).is_some() { return Ok(()); }` (`ghosts.rt:429`) with per-call-site pick resolution (`CALL-Brand-Trait` inside `f-given` or standalone `f-CALL-Brand-Trait`, falling back to shared `Brand-Trait` when only one function-wide pick is written) so a single function can instantiate the same ghost-only trait with different runtime arguments across multiple calls (e.g., `run::<Brand>(3)` and `run::<Brand>(5)`).
  - Keep `has_branded_variable` (`ghosts.rt:432,449`) fail-closed so local variables typed with `Brand` still cannot silently disagree with callee picks.
- **Dogfood and test in `tests/programs/keyed/bank/` and `proof-terms/tests/examples/ghosts/`:**
  - Simplify [`rattle/tests/programs/keyed/bank/src/main.rt`](/rattle/tests/programs/keyed/bank/src/main.rt) to call `run::<Brand>` directly with distinct per-call-site picks in one function, deleting the `one_day` wrapper workaround.
  - Add positive proof tests in `rattle/compiler/proving/proof-terms/tests/examples/ghosts/` exercising settled `Brand` picks over lifetime-bearing and generic parameters (e.g., slice length `xs.len` on `&'a [T]`, plain metadata field on `&'a Wrapper<T>`, and `&mut [u64]`'s `.old` value) as well as multiple distinct per-call-site `Brand` picks in one function.
  - Add negative soundness tests confirming that (a) an `Ends`-dependent `Brand` pick reading a mutable `&mut`'s `.new` value or an arbitrary generic `T`'s decoded value is rejected by the `-settled` goal, (b) `Brand` on a trait with a non-ghost method is still rejected, and (c) `has_branded_variable` still fails closed.
- **Verification & bootstrap:**
  - Update [`rattle/compiler/proving/proof-terms/README.md`](/rattle/compiler/proving/proof-terms/README.md#L361-L367) and `rattle/docs/REFERENCE.md` / `skills/rattle/` to document standalone `f-Brand-Trait` and per-call-site `CALL-Brand-Trait` picks (including the `-settled` requirement).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Fix documentation and skill contradictions and document buried Rattle and AnTT features](/quest/m1/docs-and-skills-truthfulness-upgrade.md) - documents `Brand` and standalone `f-CALL-ghosts`
- [Add Element::update, reusable PCM algebras to core::algebra, and leveled KeyedMutex](/quest/m4/expand-core-algebra-and-leveled-keyed-mutex.md) - complementary safe ghost-state ergonomics (`Brand` + `core::algebra` + `KeyedMutex`)

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
