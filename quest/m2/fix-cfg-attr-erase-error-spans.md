# [S] Map step-2 cfg_attr erase error spans back to original source offsets

## Goal

Map all step-2 `erase` parser and unmatched-bracket error spans back from the `cfg_attr`-expanded intermediate buffer to original source byte offsets (while preserving already-original `mark.attribute` spans) so both terminal and `--diagnostic-format json` diagnostics report exact byte, line, and column locations after multi-attribute `cfg_attr` expansions.

Non-goals: making `cfg_attr`-erased buffers the same byte length as the original source (impossible when `#[cfg_attr(c,a,b)]` has only a 1-byte comma where 3-byte `]#[` or 4-byte `]#![` must be inserted), or changing diagnostic formatting when no multi-attribute `cfg_attr` expansion occurred.

## Plan

Decided 2026-12-28 (triage, `/quest-import`): ✅ plan this `[S]` `m2` quest to unshift step-2 `erase` error spans through `added` inside `owners` after [`/quest/m2/weak-contract-lints-and-json-cli.md`](/quest/m2/weak-contract-lints-and-json-cli.md) (open PR `#52`) lands (rejected: inline `[XS]` fix because it depends on PR `#52`'s `ErasedFile.added`/`--diagnostic-format json` and requires AnTT proof updates plus a 5-stage bootstrap; folding into PR `#52` because `#52` is already validated and the bug predates `#52`; same-length buffer overwrite because `#[cfg_attr(c,a,b)]` has only a 1-byte comma between attributes; closing as a `.rs` non-goal because `.rs` support was explicitly kept on 2026-12-28).

- **Root cause:**
  - In `.rs` files (`conditions.allows_any == true` in [`rattle/compiler/resolve/src/collect/options.rt`](/rattle/compiler/resolve/src/collect/options.rt#L106-L111), [`rattle/compiler/syntax/expand/src/erase/attribute.rt`](/rattle/compiler/syntax/expand/src/erase/attribute.rt#L150-L166)), `Plan::keep` ([`rattle/compiler/syntax/expand/src/erase/plan.rt`](/rattle/compiler/syntax/expand/src/erase/plan.rt#L175-L203)) emits `Filler::Between { is_inner }` (`]#[` or `]#![`), so step 1 (`erase` / `Text::edited` / `Text::replace` in [`rattle/compiler/syntax/expand/src/erase.rt`](/rattle/compiler/syntax/expand/src/erase.rt#L159-L182), [`#L272-L297`](/rattle/compiler/syntax/expand/src/erase.rt#L272-L297)) builds a longer intermediate buffer `first`.
  - When a false `#[cfg(...)]` or `#[test]` triggers step 2 ([`rattle/compiler/syntax/expand/src/erase/owners.rt`](/rattle/compiler/syntax/expand/src/erase/owners.rt)), syntax and unmatched-bracket errors from `Found::touching(text, &gaps)` ([`#L33`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L33)) and `errors_in` / `errors_in_nodes` ([`#L46`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L46), [`#L306-L340`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L306-L340)) carry byte spans in `first`'s shifted coordinates (`edits_past_attributes` at [`#L52-L85`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L52-L85) replaces unmarked attributes and table rows via same-length `blanked`, so `bare` shares `first`'s byte offsets).
  - On `Err(errors)`, `Contents::parse_code` ([`rattle/compiler/driver/src/modules.rt`](/rattle/compiler/driver/src/modules.rt#L177-L221), line [`194`](/rattle/compiler/driver/src/modules.rt#L194)) falls back to `text = source` (and in PR `#52` sets `added = Vec::new()`), causing both terminal output (e.g. reporting line 5 instead of line 4) and `--diagnostic-format json` (`"start_byte": 131` instead of `128`) to report shifted locations against the original file.
- **Selective span unshifting inside `rattle/compiler/syntax/expand/src/erase/owners.rt`:**
  - Pass `&added` (computed by PR `#52`'s `added_by(&plan.edits, &positions)` in [`rattle/compiler/syntax/expand/src/erase.rt`](/rattle/compiler/syntax/expand/src/erase.rt)) into `owners::edits` and `owners::edits_past_attributes` -> `owners::edits_with`.
  - When `text.is_file && !added.is_empty()` (`erase_in_expansion` at [`rattle/compiler/syntax/expand/src/erase.rt`](/rattle/compiler/syntax/expand/src/erase.rt#L80-L103) sets `is_file: false` and discards spans), unshift step-2 spans back from `first` coordinates to original `source` coordinates by mapping `start` and `end = start.saturating_add(span.len() as usize)` independently (mirroring PR `#52`'s `Shift::on_disk` / `Shift::moved` in `rattle/compiler/driver/src/modules/shift.rt`: subtract the count of `added` byte positions `< pos`, then build `Span::new(to_u32(start), to_u32(end.saturating_sub(start)))`), so spans crossing synthetic `]#[` / `]#![` fillers shrink accurately.
  - **Double-unshift guard:** `owners::edits_with` ([`rattle/compiler/syntax/expand/src/erase/owners.rt`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L26-L49)) mixes `mark.attribute.span()` ([`#L41`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L41), already in **original** coordinates from step 1) and `errors_in(text, file, &erased)` ([`#L46`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L46), in **shifted `first`** coordinates) into the same `misplaced` vector before `fail_on(misplaced)?` ([`#L47`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L47)). Do **not** blanket-unshift all errors returned by `owners::edits*` in `erase.rt`; unshift only `Found::touching`'s `errors` ([`#L33`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L33)) and `errors_in`'s errors ([`#L46`](/rattle/compiler/syntax/expand/src/erase/owners.rt#L46)) inside `owners::edits_with` *before* appending to `misplaced` and sorting via `fail_on`. Step-1 `Plan::new` and `forbidden_at` errors are already in original `source` coordinates and remain untouched.
  - **Preamble composition:** `Contents::parse` ([`rattle/compiler/driver/src/modules.rt`](/rattle/compiler/driver/src/modules.rt#L166-L175)) strips UTF-8 BOM / `#!` shebang via `rs_files::without_preamble` ([`rattle/compiler/driver/src/modules/rs_files.rt`](/rattle/compiler/driver/src/modules/rs_files.rt#L12-L19)) and adds `shift.preamble` (from PR `#52`) when rendering spans returned by `parse_code`. Returning post-preamble, pre-`cfg_attr` `source` spans from `erase_in_file` composes cleanly without double-counting the preamble.
- **Proofs & bootstrap gates:**
  - Update AnTT invariants and proofs in [`rattle/compiler/syntax/expand/proofs/Invariants/Erase.antt`](/rattle/compiler/syntax/expand/proofs/Invariants/Erase.antt), [`rattle/compiler/syntax/expand/proofs/Invariants/Erase/Owners.antt`](/rattle/compiler/syntax/expand/proofs/Invariants/Erase/Owners.antt), [`rattle/compiler/syntax/expand/proofs/Answers/Erase.antt`](/rattle/compiler/syntax/expand/proofs/Answers/Erase.antt), and [`rattle/compiler/syntax/expand/proofs/Answers/Erase/Owners.antt`](/rattle/compiler/syntax/expand/proofs/Answers/Erase/Owners.antt) as required (`//compiler/syntax/expand:expansion` in [`rattle/compiler/syntax/expand/BUILD.bazel`](/rattle/compiler/syntax/expand/BUILD.bazel#L7-L22) is `large = True`, `threads = 8`).
- **Tests & verification:**
  - Add golden tests (extending PR `#52`'s `rattle/tests/unproved/diagnostics.sh` and/or dedicated expansion tests) covering:
    - The `#69` reproducer (multi-attribute `#[cfg_attr(unix, inline, must_use)]` + omitted `#[cfg(test)] mod tests { fn t() {} }` + `fn g( {`) asserting exact terminal line 4 and `--diagnostic-format json` `"start_byte": 128`.
    - Single- and multi-attribute outer `#[cfg_attr(...)]`, nested `cfg_attr`, and inner `#![cfg_attr(...)]` (`]#![`).
    - Omitted `#[cfg(...)]` and `#[test]` items, including an error span crossing a synthetic `]#[` / `]#![` filler so `end` shrinks properly.
    - Misplaced `#[cfg(...)]` (`mark.attribute`, already unshifted) mixed with a shifted `errors_in` / unmatched-bracket error in the same file, asserting zero double-unshifting and accurate ordering.
    - UTF-8 multibyte text, BOM (`\xef\xbb\xbf`), and `#!` shebang preamble combined with multi-attribute `cfg_attr` + omitted item + syntax error.
    - Macro expansion frames and ordinary type diagnostic non-regression.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirm byte-identical stages 4 and 5 on `x86_64-linux`) and verify `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.

## Required

- [Add --weak-contracts linting and machine-readable JSON CLI outputs](/quest/m2/weak-contract-lints-and-json-cli.md) - introduces ErasedFile.added, added_by, Shift, and --diagnostic-format json

## Closes

- [#69](https://github.com/kixel-ai/rattle/issues/69)

## Hosts

- linux
- x86_64 - rebuilds rattle/build/rattle and verifies //library/core..std, //compiler:proved, and //compiler:verdicts
