# [S] Stop borrowck Showing walk from treating unprojected generic adapter witnesses as shown

## Goal

Refine the post-PR `#110` `Showing` loop-based walk in [`rattle/compiler/borrowck/src/regions/unheld.rt`](/rattle/compiler/borrowck/src/regions/unheld.rt) (preserving zero recursion per [`rattle/compiler/borrowck/README.md`](/rattle/compiler/borrowck/README.md) and [`rattle/compiler/cli/tests/recursion`](/rattle/compiler/cli/tests/recursion)) so witness arguments of generic adapters do not mark unheld outer generic parameters as shown unless an associated type actually projects through that witness — accepting `rustc`-valid nested `'static` generic closures while keeping every PR `#110` soundness regression strictly refused.

Non-goals: churning open PR `#110` mid-review/merge, dropping witness arguments unconditionally (which would unsoundly accept adapters projecting associated types such as `impl Future<Output = F::Output>`), introducing recursive walks in `borrowck`, or overlapping with [`/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md`](/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md).

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#254`): ✅ plan as a standalone `[S]` `m2` follow-up gated via `## Required` on [`/quest/m2/close-frontend-lexer-and-borrowck-soundness.md`](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) (PR `#110`), refining `Showing` in `borrowck/src/regions/unheld.rt` after PR `#110` lands (rejected: inline fix because the `Showing`/`Holding` walk does not exist on `main` yet; folding into PR `#110` which is already a reviewed `[M]` soundness PR resolving conflicts to land; folding into 4-workstream `harden-const-eval-borrowck-and-frontend-patterns.md`; closing and requiring users to add spurious `T: 'static` bounds on `rustc`-accepted generic code).

- **Root cause (introduced in PR `#110`'s `unheld.rt`):**
  - On `main`, [`rattle/compiler/borrowck/src/regions/unheld.rt`](/rattle/compiler/borrowck/src/regions/unheld.rt) does not yet contain `Showing`/`Holding` and accepts nested generic adapters.
  - In PR `#110`, an `Origin::Opaque` returned `impl Trait` without an explicit `+ 'a` promise has `definition.promised() == None`, so `unheld_front` returns `None` (`holds_all == true`).
  - When `Showing::enter` walks an outer closure's output containing an inner `wraps`'s opaque `impl Fn() -> u8`, `holds_all == true` causes `enter` to call `add_all` on **all** type arguments of the inner opaque type — including the `Witness` argument for `F: Fn() -> R`, which carries the inner closure type parameterized by the outer function's generic `T`.
  - Meanwhile, `named_by` conservatively maps every `Parameter::Witness(_)` to `Met::Any` (`add_all`), propagating `T` as shown even though the witness contributes no associated-type projection referencing `T`.
- **1. Refine witness handling in [`rattle/compiler/borrowck/src/regions/unheld.rt`](/rattle/compiler/borrowck/src/regions/unheld.rt):**
  - Keep the entire walk strictly iterative / loop-based so `//compiler/cli/tests/recursion/...` stays green (zero recursion in `borrowck`).
  - Distinguish witness parameters and witness arguments in `Showing` (`enter`, `add_use`/`meet`/`add_argument`, `named_by`): do not mark unheld outer generics as shown merely because they appear inside a `Witness` argument of a generic adapter unless an associated type projects through that witness (or inspect the concrete `Origin::Opaque` return type's own `Holding` even when `definition.promised().is_none()`).
  - Document and prove the exact soundness invariant: any associated-type projection through a witness (e.g., `waits<F: Future>(f: F) -> impl Future<Output = F::Output>` from PR `#110`'s `rattle/compiler/borrowck/tests/exposed.rt`) MUST still propagate the witness's generics/lifetimes as shown so PR `#110`'s `bad_type_behind_others` and `bad_item_behind_others` remain refused.
- **2. Update borrowck AnTT proofs:**
  - Update [`rattle/compiler/borrowck/proofs/Invariants/Regions/Unheld.antt`](/rattle/compiler/borrowck/proofs/Invariants/Regions/Unheld.antt) and [`rattle/compiler/borrowck/proofs/Answers/Regions/Unheld.antt`](/rattle/compiler/borrowck/proofs/Answers/Regions/Unheld.antt) for any changed loop state or helper invariants.
- **3. Positive & negative regression tests ([`rattle/compiler/borrowck/tests/`](/rattle/compiler/borrowck/tests/BUILD.bazel)):**
  - Extend PR `#110`'s `rattle/compiler/borrowck/tests/exposed.rt` (once merged) with:
    - **Positive cases (`rustc`-accepted):** one, two, and three nested `wraps` generic closure adapters passed to a `'static` / `Send + 'static` sink without `T: 'static`, owned vs borrowed captures, and `for<'a>` higher-ranked closures.
    - **Negative cases (must stay refused):** `waits` with associated `Output = F::Output` referencing a non-`'static` generic/lifetime, PR `#110`'s `bad_type_behind_others` and `bad_item_behind_others`, and nested adapters that genuinely capture or project a borrowed `T`.
- **4. Verification:**
  - Run `bazel test //compiler/borrowck/tests/... //compiler/cli/tests/recursion/...` and `quest test --tier pr` / `quest test --tier gate` (`//library/core`, `//compiler:proved`, `//compiler:verdicts`) with zero new axioms or `unproved` modules (1-stage `build/rattle-dev`, zero 5-stage bootstrap trigger since `borrowck` is outside `cli/**`).

## Closes

- [#254](https://github.com/kixel-ai/rattle/issues/254)

## Required

- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - PR `#110` introduces the `Showing`/`Holding` walk in `borrowck/src/regions/unheld.rt` and `borrowck/tests/exposed.rt`

## Related

- [Harden const-eval, borrowck, and frontend patterns](/quest/m2/harden-const-eval-borrowck-and-frontend-patterns.md) - sibling `m2` borrowck quest (disjoint from `unheld.rt`)

## Hosts

- linux
- x86_64 - builds 1-stage `build/rattle-dev` and proves `//library/core`, `//compiler:proved`, `//compiler:verdicts`, `//compiler/borrowck/tests/...`, and `//compiler/cli/tests/recursion/...`
