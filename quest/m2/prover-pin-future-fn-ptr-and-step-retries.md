# [M] Port prover wave 2 (Pin/Future/Fn-ptr proofs, ZST layouts, step-limit retries, incremental fixes)

## Goal

Eliminate recurring proof-generation refusals and AnTT step-limit failures hit by large real-world Rattle crates (`snek`, `moq`, `kodecs`, `klaw`) by porting the post-PR-`#55` proved compiler/prover wave from `cykaan/rattle-tr`, `rattle-foundation/rattle`, `rattlelang/rattle`, `openrattleorg/rattle`, `disturbing/rattled`, and `petr-bauch/rattle` — covering `Pin<Box<dyn Trait>>`, `&pin mut` `Copy` writes, sole-ZST struct layouts, automatic finer-slice retries on AnTT step limits, type-alias witnesses, HRTB `fn`/closure/returned-future proofs, and small native frontend/incremental fixes — with zero new axioms.

Non-goals: duplicating `cykaan/rattle-tr`'s earlier 25 prover-memory/GAT commits through `110759c57` (owned by [`/quest/m2/prover-memory-scaling-and-gat-proofs.md`](/quest/m2/prover-memory-scaling-and-gat-proofs.md), PR `#55`), `Any`/`Error` downcasts (fed into `prove-stdlib-any-downcast-and-ban-unproved.md`), or Rust-dialect (`.rs`) compatibility changes.

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2): ✅ land the verified Dec 26–31 prover/pinning/future/fn-ptr/retry wave as an independent parallel `[M]` `m2` quest (`## Related` to PR `#55` so it does not collide with `#55`'s active branch).

- **Post-PR-`#55` `cykaan/rattle-tr` proved prover & layout wave (11 commits after `110759c57`, Apache-2.0):**
  - **`ccba7e7d`**: `Pin<Box<dyn Trait>>` lends `&self` (proved in `rattle/logic/contracts/src/Proofs/Dyn.antt` + `alloc/proofs/Pin/Objects.antt`).
  - **`ea23121c`**: `Layouts` keeps a struct's sole variant even when ZST/uninhabited (unblocks `&T -> &Struct<T>` for abstract `T`, with updated backend/layout/logic proofs).
  - **`3ac7f07a` & `70f18652`**: automatically retry sliced crate `verdict` linking in finer parts (`finely_linked`) and split proof-terms into additional lemmas when AnTT hits its step limit.
  - **`b8142bd5` & `1b04c93e`**: give type aliases the same witnesses as their expanded types, lift witness search cap past 1024, and emit proofs for types supplied to associated types.
  - **`66b642a9`, `8b9a7bc9`, `e12e5021`, `846b3320`**: four proved pinning/future/associated-type proof-term fixes (`Future: Send` associated-type lifetimes, pin-field drop after unused lifetime, `Unpin` impl naming pin-field lifetime checked by borrowck, pin field beside bounded-type field).
  - **`f83f00cf`**: `simplify` invariants for `is_below`/`is_stored_after`.
- **Pinned `Copy` writes & async/future/fn-ptr proof suite (Apache-2.0):**
  - **`rattlelang/rattle#92` (`a98cd73e`)**: allow proved overwriting of a `&pin mut` field whose type is `Copy` without requiring `Unpin` ([`rattle/compiler/proving/proof-terms/src/ownership/pins.rt`](/rattle/compiler/proving/proof-terms/src/ownership/pins.rt), reusing `CopyLaws::is_unpin` + `unpin_by_fields`).
  - **`rattle-foundation/rattle` (`#1427`, `#1344`, `#1345`, `#1244`, `#1220`, `#1206`, `#1183`) + `openrattleorg/rattle#8926` (`a287dcf7`)**: 8 proved compiler commits fixing returned-future argument lifetimes, HRTB `fn(&u8)->&u8` behind `Fn` bounds, multi-bound shared associated-type lifetime families on `async fn`, closure `Drop` ending `&mut` borrows, kept `fn` pointers in returned futures, and cross-crate `async fn` closure impl headers.
- **Small native frontend, incremental, and prover-DX wins (Apache-2.0):**
  - `openrattleorg/rattle#2195` (`d155723a` + `10dd29b2`, `promotion.rt` `Head::Function` return covariance) and `#8951` `763be6c0` (remove recursion on nested `let .. else` in `resolve/checks/cycles.rt`).
  - `disturbing/rattled#180`: recheck `str` and slice impls when a local trait changes in incremental sessions (`rattle/compiler/resolve/src/interface/mentions.rt`).
  - `petr-bauch/rattle` (`c749f7ff`, `#6`): infer a 1-arg recursive function's `size` from `specs.size` (skip `--list-only`/`--dump-module` CLI flags here so this quest stays out of `rattle/compiler/cli/**` and avoids a 5-stage bootstrap migration; `rattle contract-list` already covers machine-readable listing).
- **Provenance & verification:**
  - Record full Apache-2.0 provenance (source repo, PR/commit SHA, original author) in commit messages.
  - Add targeted regression proof tests covering `Pin<Box<dyn Trait>>`, `&pin mut` `Copy` overwrite, ZST-variant `&T -> &Struct<T>`, HRTB `fn` behind `Fn`, returned-future arguments, and incremental local-trait rechecks.
  - Run `quest test --tier pr` and `quest test --tier gate` proving `//library/{core..std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - sibling `m2` PR (`#55`) porting `cykaan/rattle-tr` commits through `110759c57`
- [PR #108](https://github.com/kixel-ai/rattle/pull/108) - landed `f-size-bound` for recursive totality, which the `size` inference port must respect

## Hosts

- linux
- x86_64 - rebuilds compiler and proves `//library/...`, `//compiler:proved`, and `//compiler:verdicts`
