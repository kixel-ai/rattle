# [XS] Wire #[cold] on core::hint::cold_path

## Goal

Make `core::hint::cold_path()` carry `#[cold]` and export `is_cold: true` through `rattle bodies` (`mir_library::Hint`)—verifying both downstream `mir2rs`/`mir2llvm` and native Rattle O3 behavior—without changing MIR, adding `unlikely(bool) -> bool`, requiring a bootstrap migration, or breaking zero-effect proofs.

Non-goals: adding `core::hint::unlikely(bool) -> bool` (subsumed by `cold_path()`, matching Rust 1.95), adding a new MIR `Intrinsic::ColdPath`, changing Rattle O3's [`rattle/compiler/backend/passes/optimize/src/heuristics/sites.rt`](/rattle/compiler/backend/passes/optimize/src/heuristics/sites.rt) cold-arm propagation, or editing `kixel-ai/snek` (tracked in [`kixel-ai/snek#729`](https://github.com/kixel-ai/snek/issues/729)).

## Plan

Decided 2026-12-29 (maintainer, `/quest-import` `#155`): ✅ fix `core::hint::cold_path()` in place in [`rattle/library/core/src/hint.rt`](/rattle/library/core/src/hint.rt) with zero MIR/bootstrap-migration changes and skip `unlikely(bool) -> bool` (rejected: adding a new MIR `Intrinsic::ColdPath` in `m2`; adding `unlikely`; closing `#155`).

- **Existing pipeline already works end-to-end:**
  - [`rattle/library/core/src/hint.rt:28-29`](/rattle/library/core/src/hint.rt#L28-L29) already defines `#[inline] pub const fn cold_path() {}` (missing `#[cold]`).
  - [`rattle/compiler/resolve/src/attributes.rt:52,131,391-408`](/rattle/compiler/resolve/src/attributes.rt#L391-L408) and [`rattle/compiler/resolve/src/headers/function.rt:168-179`](/rattle/compiler/resolve/src/headers/function.rt#L168-L179) already parse `#[cold]` and `#[inline(..)]`.
  - [`rattle/compiler/driver/src/bodies.rt:211-230`](/rattle/compiler/driver/src/bodies.rt#L211-L230) and [`rattle/compiler/backend/bodies/src/summary.rt:22-88`](/rattle/compiler/backend/bodies/src/summary.rt#L22-L88) already export `Hint { is_inline, is_insistent, is_cold }` in `rattle bodies`, and `snek`'s `mir2rs` (`#[inline(never)] #[cold]`) and `mir2llvm` (`noinline cold`) already consume both.
- **Concrete steps:**
  1. Check empirically via a small branch-heavy reproducer (mirroring `kodecs-opus/src/celt/vq.rt:265` `place_pulses`) whether plain `#[cold]` vs `#[cold] #[inline(never)]` on [`rattle/library/core/src/hint.rt:28-29`](/rattle/library/core/src/hint.rt#L28-L29) produces better branch layout without premature DCE or spurious register spills/calls across **both** downstream `mir2rs`/`mir2llvm` and native Rattle O3 (prefer plain `#[cold]` unless the measurement favors `#[inline(never)]`: Rattle's native O3 optimizer never inlines `hint.is_never()` at [`rattle/compiler/backend/passes/optimize/src/heuristics/advisor.rt:378,422,690`](/rattle/compiler/backend/passes/optimize/src/heuristics/advisor.rt#L378-L690)—emitting a real call to an empty function—while `calls_cold` at [`rattle/compiler/backend/passes/optimize/src/heuristics/plan.rt:541`](/rattle/compiler/backend/passes/optimize/src/heuristics/plan.rt#L541) already marks calls to `#[cold]` functions as cold; record the measurement in PR `## Validation`, and if an empty `#[cold]` function still exhibits LLVM DCE or spill hazards downstream, keep plain `#[cold]` here so `rattle bodies` sets `is_cold: true` and note the finding for [`kixel-ai/snek#729`](https://github.com/kixel-ai/snek/issues/729)'s `llvm.assume ["cold"()]` lowering).
  2. Update [`rattle/library/core/src/hint.rt:28-29`](/rattle/library/core/src/hint.rt#L28-L29), replacing `#[inline]` with the verified `#[cold]` or `#[cold] #[inline(never)]` attributes while keeping `pub const fn cold_path() {}` `no_effects` / `no_more`, and update the stale module doc comment at [`rattle/library/core/src/hint.rt:4`](/rattle/library/core/src/hint.rt#L4) (which currently claims only `black_box`, `prefetch`, and `spin_loop` do anything yet).
  3. Add a regression test verifying `rattle bodies` exports `is_cold: true` on `core::hint::cold_path` and that callers using `core::hint::cold_path()` still prove under `limited_to { no_more }` and `#![never_panics]` with zero proof cost.
  4. Rebuild `rattle/build/rattle` via seeded `./bootstrap.sh` (standard `hash_compiler` rebuild, zero bootstrap migration, byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test --tier gate` (`reference-check`, `rattle-proofs`) with zero new axioms.

## Related

- [#155](https://github.com/kixel-ai/rattle/issues/155) - parent issue (owned by [`/quest/m1/round-ties-even-maybenan-and-simd.md`](/quest/m1/round-ties-even-maybenan-and-simd.md))
- [Add MaybeNan and StdFloat round_ties_even](/quest/m1/round-ties-even-maybenan-and-simd.md) - sibling `[S]` `m1` quest split from `#155`
- [kixel-ai/snek#729](https://github.com/kixel-ai/snek/issues/729) - optional downstream lowering of `core::hint::cold_path` to Rust `core::hint::cold_path()` / LLVM `llvm.assume ["cold"()]` if needed

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` (stages 4 == 5) and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
