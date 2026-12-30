# [S] Replace 64-bit usize::MAX sentinel in faithful::next_one with a 32-bit-portable bound

## Goal

Replace the 64-bit-folded `usize::MAX` sentinel in private [`rattle/library/core/src/num/elementary/faithful.rt:103-114`](/rattle/library/core/src/num/elementary/faithful.rt#L103-L114) (`next_one`) with a 32-bit-portable bounded sentinel (`limit` = `N`, or `64` with `N ≤ 64` plumbed into callers) so all 8 `Simd::*_faithful` fallback loops (`exp`, `exp2`, `ln`, `log2`, `log10`, `sin`, `cos`, `powf`) translate cleanly to 32-bit targets (`mir2rs` `rt::word` and `mir2llvm -> wasm32` `narrowed`, unblocking `kixel-ai/snek#681` and `moq-dev/kodecs#823`), with zero new axioms.

Non-goals: changing public [`rattle/library/core/src/ptr/addresses.rt:187`](/rattle/library/core/src/ptr/addresses.rt#L187) (`align_offset` returning `usize::MAX`, which is required by Rust's public API), silently truncating 64-bit `usize::MAX` constants inside `mir2rs`/`mir2llvm`, changing `next_one`'s return type to `Option<usize>` (adds discriminant/register pressure contrary to [`faithful.rt:47`](/rattle/library/core/src/num/elementary/faithful.rt#L47)), or churning open ready PR `#22` ([`/quest/m1/unblock-32bit-stdlib-proofs.md`](/quest/m1/unblock-32bit-stdlib-proofs.md)).

## Plan

Decided 2026-12-29 (triage, `/quest-import` `#147`): ✅ plan as `[S]` in `m1` using a parameterized sentinel `next_one(bits: u64, start: usize, limit: usize) -> usize` returning `limit` (`N`) (or plumbing `N ≤ 64` if returning literal `64`), rather than an inline `[XS]` fix (because `.rt` edits in `library/core` change `hash_compiler` and require `./bootstrap.sh build/rattle` + full `rattle-proofs`) or truncating `usize::MAX` in `mir2rs`/`mir2llvm` (rejected: breaks fail-closed 32-bit constant checking; rejected: `Option<usize>` return adding discriminant/register pressure contrary to `faithful.rt:47`; rejected: churning open ready PR `#22`).

- **Proof constraint verified against the codebase:**
  - Issue `#147` assumed `mended`/`both_mended` already have `N ≤ 64` in scope, which is false: `SupportedLaneCount` does not expose `N ≤ 64` to proofs ([`rattle/library/core/src/simd/mask.rt:74`](/rattle/library/core/src/simd/mask.rt#L74)), and `settled`/`mended`/`both_settled`/`both_mended` ([`rattle/library/core/src/num/elementary/faithful.rt:33-101`](/rattle/library/core/src/num/elementary/faithful.rt#L33-L101), [`rattle/library/core/src/num/elementary/faithful/vector.rt:53-60,111-126`](/rattle/library/core/src/num/elementary/faithful/vector.rt#L53-L60), [`rattle/library/core/specs/Numbers/Elementary/Faithful/Vectors.antt:73-88`](/rattle/library/core/specs/Numbers/Elementary/Faithful/Vectors.antt#L73-L88)) have neither `requires { N ≤ 64 }` nor `panics_only_if { 64 < N }`.
  - Returning literal `64` without `N ≤ 64` leaves `64 < N` unrefuted in the loop invariants at [`rattle/library/core/proofs/Invariants/Num.antt:101,111`](/rattle/library/core/proofs/Invariants/Num.antt#L99-L117).
- **Replace the `usize::MAX` sentinel in `faithful.rt::next_one`:**
  - **Recommended implementation:** parameterize `fn next_one(bits: u64, start: usize, limit: usize) -> usize` returning `limit` when `start >= 64 || (bits >> start) == 0` (and clamped at `limit` if `start + trailing >= limit`), with `requires { start ≤ limit }` and `ensures found { result < limit → test_bit bits result ≡ true }`, called with `N` from `mended` and `both_mended` ([`faithful.rt:48-65`](/rattle/library/core/src/num/elementary/faithful.rt#L48-L65), [`83-101`](/rattle/library/core/src/num/elementary/faithful.rt#L83-L101)). This emits only small `N ≤ 64` constants in MIR, requires zero `N ≤ 64` plumbing across `Vector`/`Misses`/`Attempts`/`settled`, and preserves single-register loop codegen.
  - *(Fallback if literal `64` is preferred: also plumb `N ≤ 64` from `Mask::to_bitmask`'s `ensures count` at [`rattle/library/core/src/simd/mask.rt:96`](/rattle/library/core/src/simd/mask.rt#L96) through `Misses`/`Attempts`/`AttemptsBoth` and `requires { N ≤ 64 }` on `settled`/`mended`/`both_settled`/`both_mended`.)*
  - Update the four `next_one` proofs in [`rattle/library/core/proofs/Numbers/Elementary/Faithful/Goals.antt:419-466`](/rattle/library/core/proofs/Numbers/Elementary/Faithful/Goals.antt#L419-L466) (and [`rattle/library/core/proofs/Invariants/Num.antt:99-117`](/rattle/library/core/proofs/Invariants/Num.antt#L99-L117) if needed).
  - Leave public [`rattle/library/core/src/ptr/addresses.rt:187`](/rattle/library/core/src/ptr/addresses.rt#L187) (`align_offset`) at `usize::MAX` as required by the Rust API.
- **Verification & bootstrap:**
  - Add a test/check confirming `next_one`'s lowered MIR contains no `usize` constant `> u32::MAX`, plus boundary tests covering no missed lanes, last lane 63 missed, and all lanes missed across `mended`/`both_mended`.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and run `quest test` (`reference-check`, `rattle-proofs`) proving `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Closes

- [#147](https://github.com/kixel-ai/rattle/issues/147)

## Related

- [Fix 32-bit core, alloc, heap, and std proof blockers](/quest/m1/unblock-32bit-stdlib-proofs.md) - sibling `m1` 32-bit stdlib quest (PR `#22`, does not touch `faithful.rt`)
- [Add 32-bit BuildTarget and Host model for proven 32-bit MIR verdicts](/quest/m1/add-32bit-mir-target-and-host.md) - full 32-bit target modeling

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and proves `library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
