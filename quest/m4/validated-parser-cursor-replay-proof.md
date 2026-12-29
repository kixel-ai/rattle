# [S] Provide a reusable replay lemma and worked proof for validated immutable parser cursors

## Goal

Unblock zero-allocation borrowed parser-iterator proofs for `kodecs-rtmp` AMF0 / FLV (`moq-dev/kodecs#824`) by providing a reusable, zero-axiom pure replay specification/lemma and worked example (flat records, nested containers, and malformed/truncated counterexamples) establishing that a deterministic parser validated over an immutable `&[u8]` slice replays each `next()` read deterministically, consumes a prefix, preserves validity on the remainder, and cleanly states the closed-boundary condition under which slicing a sub-container and resetting nesting depth is sound.

Non-goals: weakening `RattleTyping.Rules.StatedFacts.by_decoding` (which is a per-memory-model fact, not a relational replay theorem), turning inconsistent reparses into silent end-of-stream truncation, or adding a compiler parser-derivation macro.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan` `#100`): ✅ scope `#100` in `m4` as a reusable pure AnTT replay specification/lemma + worked proved Rattle example and documentation (not a compiler change or iterator behavior change), preserving loud failure on unverified reparse mismatches (rejected: hacking `by_decoding` to claim relational replay; deferring without a worked pattern for `kodecs`).

- **Reusable pure parser-replay specification & lemma (`rattle/library/core/specs/` or `rattle/library/std/specs/` + docs):**
  - Define a small, reusable pure AnTT transition/replay spec and proved lemmas over an immutable byte slice (`List ℕ` / `Slice u8`):
    - Explicitly state parser determinism (`step bytes offset state ≡ result`) and the offset/remaining-slice relation (`0 ≤ offset ≤ next_offset ≤ length bytes`).
    - Prove single-step and multi-step replay: if an upfront validation walk succeeds over `bytes` starting from `(offset, state)` (witnessing valid boundaries, consumed prefixes, and final closed state), then replaying `step` from the same byte slice identity and equivalent `(offset, state)` returns the exact same parsed value and next cursor `(next_offset, next_state)` with remaining validity preserved.
    - Explicitly formulate and prove the **closed-boundary slice-cutting / depth-reset lemma**: cutting `bytes` to `sub = slice bytes start end` and resetting nesting depth to `0` is sound if and only if the validated boundary is closed (no open nested container, pending length frame, or inherited depth state, and `step` is prefix-independent outside `[start, end)`).
- **Worked proved Rattle example & counterexamples (`rattle/tests/programs/`):**
  - Build a zero-allocation, zero-axiom proved example crate under `rattle/tests/programs/` (e.g. `parser_cursor/`) exercising:
    1. A flat record sequence (modeling FLV-style tags) validated once up front and replayed via a borrowed cursor `next()` proved to succeed (`#[never_panics]`, no silent truncation) for every validated element.
    2. A nested length-/marker-delimited container (modeling AMF0 objects/arrays) exercising closed-boundary slice cutting and depth reset, plus a nested-container iterator.
    3. Negative/malformed & truncated counterexample tests confirming that open-boundary slicing, truncated prefixes, or depth-dependent parsers fail validation / cannot discharge the closed-boundary lemma.
    4. Differential test asserting the upfront validation walk yields identical items and offsets as repeated `next()` calls across empty, truncated, duplicate, nested, and boundary inputs.
- **Documentation & verification:**
  - Document the replay pattern beside `by_decoding` ([`rattle/logic/typing/src/Rules/StatedFacts.antt:68-74`](/rattle/logic/typing/src/Rules/StatedFacts.antt#L68-L74)) in [`rattle/docs/GUIDE.md`](/rattle/docs/GUIDE.md) / [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) so downstream `kodecs` crates can import the lemma and pattern directly.
  - Run `quest test` (`reference-check`, `rattle-proofs`) plus `bazel test //tests/programs/parser_cursor:all` on `x86_64-linux` (rebuilding `rattle/build/rattle` via `./bootstrap.sh build/rattle` only if `library/core..std` `.rt` files are modified; pure `.antt` specs in `library/core` still prove `library/core..std`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms).

## Closes

- [#100](https://github.com/kixel-ai/rattle/issues/100)

## Hosts

- linux
- x86_64 - proves the replay lemmas, worked parser-cursor example, and `library/core..std`, `//compiler:proved`, `//compiler:verdicts`
