# [M] Support limited_to and ghost parameters on async fn and #[linear] async blocks

## Goal

Enable `limited_to` effect budgets and `ghost` parameters on `async fn` and support `#[linear] async { ... }` blocks by threading `Allows` and `these-ghosts` into `AsyncClauses` and lifting hardcoded `is_linear_future = false` in elaboration (with parser/resolve support for `#[linear]` on `async` block expressions), without altering `RattleDescriptions.Futures` IO semantics.

Non-goals: adding `io` clauses or trait-method `async fn` contracts (tracked by the sibling `[L]` quest under `https://github.com/kixel-ai/rattle/issues/93`), permitting `spec` rows or starred clauses on `async fn`, or adding Group 3 derive/default features (dropped from `#93`).

## Plan

Decided 2026-12-28 (maintainer, `/quest-import` `#93`): ✅ split `limited_to`, `ghost` parameters on `async fn`, and `#[linear] async { ... }` blocks into this independent `[M]` `m2` quest ahead of the `[L]` `async fn` `io`/trait contract quest tracked by `https://github.com/kixel-ai/rattle/issues/93`, requiring no `stated_logic` IO redesign (rejected: coupling these into the `[L]` IO/trait redesign; enabling `spec` rows or starred clauses on `async fn`).

- **Lift `limited_to` and `ghost` rejections on `async fn`:**
  - In [`rattle/compiler/proving/statements/src/functions/conflicts.rt`](/rattle/compiler/proving/statements/src/functions/conflicts.rt#L96-L101), allow non-empty `summary.ghosts` on `async fn` while keeping `has_starred`, `has_io`, `has_rows`, and `keeps_defaults` rejected with `Error::ClauseOnAsyncFunction` (leaving `has_io` and `ClauseOnAsyncMethod` to the sibling `[L]` quest tracked by `https://github.com/kixel-ai/rattle/issues/93`).
  - In [`rattle/compiler/proving/statements/src/functions.rt`](/rattle/compiler/proving/statements/src/functions.rt#L86-L91), allow `clauses::limit_of(written.syntax).is_some()` on `async fn` while keeping `written_spec.is_some()` rejected with `Error::MisplacedSpec`.
- **Thread `Allows` and `these-ghosts` into `AsyncClauses` and `define_async_ensures`:**
  - In `define_async_clauses` ([`rattle/compiler/proving/statements/src/functions/futures.rt`](/rattle/compiler/proving/statements/src/functions/futures.rt#L158-L211)), thread an explicit `limited_to` `Allows` bound into the `allows` field of `AsyncClauses` (combining cleanly with `panics_only_if` / `#![never_panics]` defaults rather than unconditionally emitting `any_effects` or `panics_only_if`).
  - In `define_async_ensures` ([`rattle/compiler/proving/statements/src/functions/futures.rt`](/rattle/compiler/proving/statements/src/functions/futures.rt#L250-L296)), replace the hardcoded `.with("these-ghosts", logic("Trivial"))` at [`futures.rt`](/rattle/compiler/proving/statements/src/functions/futures.rt#L258) with the function's actual `ghost` parameter record and thread those binders through `requires`, `ensures`, `canceled`, `total_if`, and `allows` without changing `RattleDescriptions.Futures` IO semantics.
- **Support `#[linear] async { ... }` blocks:**
  - Wire parser (`Form::Async` at [`rattle/compiler/syntax/src/parser/primaries.rt`](/rattle/compiler/syntax/src/parser/primaries.rt#L107-L110)) and resolve attribute checking so `#[linear]` is accepted on `async { ... }` block expressions and preserved on the block's metadata.
  - Lift the hardcoded `is_linear_future = false` assignments for `async` blocks in [`rattle/compiler/elaborate/src/walk/functions.rt`](/rattle/compiler/elaborate/src/walk/functions.rt#L158) and `add_block` in [`rattle/compiler/elaborate/src/lib.rt`](/rattle/compiler/elaborate/src/lib.rt#L430) so `#[linear] async { ... }` omits `Drop` and enforces linear-future drop prohibition consistently with `#[linear] async fn`.
- **Verification & bootstrap:**
  - Add positive and negative prover/compile tests for:
    - `async fn` with `limited_to` (verifying allowed effects pass and disallowed effects fail).
    - `async fn` with `ghost` parameters referenced in `requires`/`ensures`/`canceled`.
    - `#[linear] async { ... }` blocks (accepted when polled to completion and rejected when dropped early).
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Related

- [#93](https://github.com/kixel-ai/rattle/issues/93) - parent issue (tracks the sibling `[L]` `async fn` `io`/trait contract quest)
- [Diagnose silent no-op attributes and wire closure inline/cold hints](/quest/m2/diagnose-silent-noop-attributes.md) - sibling `m2` quest split from `#93`
- [Stabilize specs/Allows.antt parsing and lift limited_to placement and composition restrictions](/quest/m2/ergonomic-allows-and-limited-to.md) - complementary `limited_to` ergonomics
- [Make IO contracts, syscall families, Allows.antt, and spec marks fail closed](/quest/m2/fail-closed-io-and-effect-contracts.md) - sibling `m2` effect-contract hardening

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
