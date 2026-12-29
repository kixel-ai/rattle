# [M] Diagnose silent no-op attributes and wire closure inline/cold hints

## Goal

Eliminate silent attribute no-ops in native `.rt` crates by enforcing `#[must_use]` on discarded non-`()` expressions, rejecting `#[linear]` on non-`async` functions and unsupported `#[track_caller]` placements in native `.rt` (while preserving `.rs` dialect compatibility), and plumbing closure `#[cold]`/`#[inline]` hints through proved `syntax/src/parser/hints.rt` instead of discarding them at parse time.

Non-goals: rejecting `#[must_use]` altogether or rejecting closure `#[inline]`/`#[cold]` hints in native `.rt`, breaking `.rs` dialect attribute tolerance, implementing `#[macro_derive]` cross-crate contracts or selective `#[derive_where]`/`f-defaults` (dropped from `#93`), or adding `async fn` IO/trait/clause machinery (dropped on 2026-12-29 per `rattle2/VISION.md`'s sans-IO direction).

## Plan

Decided 2026-12-28 (maintainer, `/quest-import` `#93`), amended 2026-12-29 (maintainer, `/quest-plan`): ✅ keep this `[M]` `m2` quest as the sole `## Closes` owner of [#93](https://github.com/kixel-ai/rattle/issues/93) (with `PollFn` in [`/quest/m4/stdlib-io-time-pipe-signal-contracts.md`](/quest/m4/stdlib-io-time-pipe-signal-contracts.md) and `Pending` already shipped in PR `#32`), dropping the two `async fn` quests (`async-fn-io-and-trait-contracts.md` / PR `#98` and `async-fn-limits-ghosts-and-linear-blocks.md`) to avoid permanent 5-`stated_logic`-library TCB complexity for a concurrency model `rattle2/VISION.md` replaces with single-owner sans-IO engines (rejected: carrying 5 `stated_logic` libraries of `async fn` IO/trait machinery with zero downstream callers; dropping silent no-op attribute diagnostics).
Decided 2026-12-28 (maintainer, `/quest-import` `#93`): ✅ enforce `#[must_use]` on discarded non-`()` expressions (keeping existing valid uses in-tree), reject `#[linear]` on non-`async` `fn` and unsupported `#[track_caller]` placements in native `.rt` (preserving `.rs` dialect compatibility), and wire closure `#[cold]`/`#[inline]` hints through proved `syntax/src/parser/hints.rt` instead of silently discarding them (rejected: rejecting closure hints in native `.rt`; rejecting `#[must_use]` altogether).

- **Reject `#[linear]` on non-`async` functions:**
  - [`rattle/compiler/resolve/src/attributes.rt`](/rattle/compiler/resolve/src/attributes.rt#L131-L133) currently accepts `#[linear]` on any `Kind::Function`, whereas [`rattle/compiler/resolve/src/steps.rt`](/rattle/compiler/resolve/src/steps.rt#L506) & [`#L551`](/rattle/compiler/resolve/src/steps.rt#L551) only consult it when `location.item.is_async()` (0 invalid uses in-tree).
  - Emit a resolve error whenever `#[linear]` appears on a non-`async` function.
- **Reject unsupported `#[track_caller]` placements in native `.rt`:**
  - [`rattle/compiler/resolve/src/attributes.rt`](/rattle/compiler/resolve/src/attributes.rt#L140) accepts `#[track_caller]` on any `Kind::Function`, while `is_tracked` in [`rattle/compiler/resolve/src/headers/function/parameter.rt`](/rattle/compiler/resolve/src/headers/function/parameter.rt#L27-L37) silently returns `false` for `async`, `unsafe`, `asm`, foreign/`extern` ABI, `main`, `#[test]`, and non-library trait/impl methods.
  - Diagnose those unsupported placements loudly in native `.rt` crates while preserving `.rs` dialect compatibility.
- **Enforce `#[must_use]` on discarded non-`()` expressions in native `.rt`:**
  - [`rattle/compiler/resolve/src/attributes.rt`](/rattle/compiler/resolve/src/attributes.rt#L51-L52) & [`#L136`](/rattle/compiler/resolve/src/attributes.rt#L136) currently accept and ignore `#[must_use]` (`// Nothing reads must_use yet.`), with existing uses in [`rattle/compiler/base/src/diagnostics.rt`](/rattle/compiler/base/src/diagnostics.rt#L16), [`rattle/tests/language/items/src/main.rt`](/rattle/tests/language/items/src/main.rt#L8) & [`#L32`](/rattle/tests/language/items/src/main.rt#L32), [`rattle/tests/dialect/conditions/gauges/src/lib.rs`](/rattle/tests/dialect/conditions/gauges/src/lib.rs#L34), and [`rattle/compiler/resolve/tests/src/errors.rt`](/rattle/compiler/resolve/tests/src/errors.rt#L39).
  - Thread `#[must_use]` from functions, types, and traits into expression-statement checking so discarding a non-`()` `#[must_use]` value in native `.rt` is rejected (keeping existing valid uses intact and fixing any genuinely ignored `#[must_use]` calls surfaced in-tree).
- **Preserve and thread closure `#[cold]`/`#[inline]` hints through proved `hints.rt`:**
  - `hinted_closure` ([`rattle/compiler/syntax/src/parser/primaries.rt`](/rattle/compiler/syntax/src/parser/primaries.rt#L273-L282)) calls `skip_hints(parser, true)`, and [`rattle/compiler/syntax/src/parser/hints.rt`](/rattle/compiler/syntax/src/parser/hints.rt#L32-L39) & [`#L105-L113`](/rattle/compiler/syntax/src/parser/hints.rt#L105-L113) (proved against `Rattle.syntax.specs.Hints`) silently drop `cold`/`inline` when `is_closure` is true; existing tests at [`rattle/compiler/syntax/tests/src/items.rt`](/rattle/compiler/syntax/tests/src/items.rt#L357) and [`rattle/tools/format/tests/src/cases.rt`](/rattle/tools/format/tests/src/cases.rt#L104) already write `#[inline]` / `#[inline(always)]` on closures.
  - Preserve closure `#[cold]`/`#[inline]` hints in the parser/AST instead of skipping them, update `Rattle.syntax.specs.Hints` proofs accordingly, and thread the hints through resolve/elaboration/lowering onto the generated closure function.
- **Verification & bootstrap:**
  - Add negative compile tests for invalid `#[linear]`, unsupported `#[track_caller]` placements, and discarded `#[must_use]` calls/values, plus positive tests for closure `#[cold]`/`#[inline]` preservation and `.rs` dialect compatibility.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#93](https://github.com/kixel-ai/rattle/issues/93)

## Related

- [Complete Instant::try_now, env::try_args, pipe, Signals::try_wait, and PollFn contracts](/quest/m4/stdlib-io-time-pipe-signal-contracts.md) - covers the `PollFn` `ghost reaches` item from `#93`
- [Close remaining frontend, borrowck, trait-cycle, and comment-lexer soundness holes](/quest/m2/close-frontend-lexer-and-borrowck-soundness.md) - sibling frontend/resolve hardening
- [Make rattle CLI flags, sidecar tracking, logic stamps, and optimization fallback fail closed](/quest/m2/fail-closed-rattle-cli-and-tracking.md) - complementary fail-closed compiler diagnostics

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
