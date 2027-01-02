# [M] Expose deterministic contract-hashed extern C import metadata in contract-list

## Goal

Extend `rattle contract-list` (without bloating `.rti` interfaces) to emit deterministic, contract-hashed `extern "C"` import metadata — `item_id`, `link_name`, `opaque_pointer`, `contract_hash`, and transitive dependency surfacing — preserving non-inheritance of crate-level marks on `extern` blocks ([`rattle/compiler/backend/abi/ffi/README.md:165`](/rattle/compiler/backend/abi/ffi/README.md#L165)) and failing closed on `from_macro: true` imports, so `mirtext` / `snek` consumers on every architecture reject stale `imports.axioms` on `link_name` renames, reached-type definition edits, or contract-only edits — passing a pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` modified) with zero new axioms.

Non-goals: embedding source contract clauses into `resolve::Interface` (`.rti`, which would regress `.rti` incremental early-cutoff), requiring native x86-64 `--image` verdicts for package metadata, broadening native FFI ABI support (`union`, callbacks, variadics), or duplicating the broader v2 closure / `--weak-contracts` work owned by [`/quest/m2/contract-list-v2-closure-and-weak-unknown.md`](/quest/m2/contract-list-v2-closure-and-weak-unknown.md).

## Plan

Decided 2027-01-01 (triage, `/quest-import` `#258`): ✅ plan as a standalone `[M]` `m2` quest (sized `M` for the `rattle/compiler/cli/**` 5-stage bootstrap gate) extending `rattle contract-list` additively with `item_id`, `link_name`, `opaque_pointer`, `contract_hash`, and transitive dependency surfacing, coordinated with `contract-list-v2-closure-and-weak-unknown.md` (rejected: embedding source clauses in `.rti` which breaks early-cutoff and bloats type-checking interfaces; folding into `contract-list-v2-closure-and-weak-unknown.md` which is already a dense `[M]` quest for `snek#838`/`#839` and would bloat it into `[L]` while delaying `snek#918`; inferring contracts from forwarding wrapper MIR or native `--image` verdicts).

- **Verified baseline on `main`:**
  - `resolve::Interface` (`.rti`, [`rattle/compiler/resolve/src/interface/reach.rt:191-215`](/rattle/compiler/resolve/src/interface/reach.rt#L191-L215)) omits private `extern "C"` blocks behind public wrappers and stores no contract clauses; `rattle bodies` / `rattle mir` ([`rattle/compiler/driver/src/bodies.rt:70,117`](/rattle/compiler/driver/src/bodies.rt#L70), [`rattle/compiler/backend/bodies/src/foreign.rt:14-40`](/rattle/compiler/backend/bodies/src/foreign.rt#L14-L40), [`rattle/compiler/backend/abi/ffi/foreign/src/crossing.rt:21-42`](/rattle/compiler/backend/abi/ffi/foreign/src/crossing.rt#L21-L42)) carry `ItemId`, `symbol`, and `PackedFunction` but no source contract clauses, marks, or `#[opaque_pointer]`.
  - [`rattle/compiler/cli/rattle/src/contract_list.rt:104-147`](/rattle/compiler/cli/rattle/src/contract_list.rt#L104-L147) and [`contract_list/functions.rt:50-77,224-243`](/rattle/compiler/cli/rattle/src/contract_list/functions.rt#L50-L77) **already** emit private and public `extern "C"` declarations (see [`rattle/tests/unproved/contract_list/src/lib.rt:252-265`](/rattle/tests/unproved/contract_list/src/lib.rt#L252-L265) and [`expected.jsonl:35-36`](/rattle/tests/unproved/contract_list/expected.jsonl#L35-L36)) with `path`, `header`, `unsafe`, `implementation: "foreign"`, `extern: "C"`, `marks`, written+resolved `parameters`/`result`, `from_macro`, and full `clauses`, leaving five focused gaps below.
  - Note: while `rattle verdict --mir --axiom ...` ([`rattle/compiler/cli/rattle/src/main.rt:125-128`](/rattle/compiler/cli/rattle/src/main.rt#L125-L128), [`proved.rt:163-195`](/rattle/compiler/cli/rattle/src/proved.rt#L163-L195)) works without `--image`, package-level unproved `mirtext` builds lack this declaration metadata on every architecture.
- **1. Emit `item_id`, `link_name`, `opaque_pointer`, and `contract_hash` in [`rattle/compiler/cli/rattle/src/contract_list/functions.rt`](/rattle/compiler/cli/rattle/src/contract_list/functions.rt#L224-L243):**
  - Emit canonical 64-bit hex `item_id` matching MIR bodies and `Crossing` records ([`crossing.rt:21-42`](/rattle/compiler/backend/abi/ffi/foreign/src/crossing.rt#L21-L42)) so downstream tools join declarations to reachable MIR `ItemId`s unambiguously.
  - Stop discarding the resolved `Name` inside `Implementation::C(symbol)` ([`rattle/compiler/resolve/src/collect/foreign.rt:205,301-308`](/rattle/compiler/resolve/src/collect/foreign.rt#L205), [`functions.rt:229,237`](/rattle/compiler/cli/rattle/src/contract_list/functions.rt#L229)): emit exact `link_name` (non-null string for `extern "C"` imports).
  - Emit `opaque_pointer` (`bool`, reflecting [`resolve/src/collect/foreign.rt:285`](/rattle/compiler/resolve/src/collect/foreign.rt#L285) and [`theorem/foreign.rt:85`](/rattle/compiler/proving/prover/src/theorem/foreign.rt#L85)).
  - Compute and emit a deterministic `contract_hash` (canonical digest over `item_id`, `path`, `link_name`, ABI, resolved signature, the transitive definitions of every type reached by the signature — mirroring `reached_types` / `spell_definition` in [`rattle/compiler/proving/prover/src/theorem/foreign.rt:196-205`](/rattle/compiler/proving/prover/src/theorem/foreign.rt#L196-L205) so reordering fields of a `#[repr(C)]` struct referenced in a clause changes the digest even when the type path, clause text, and C layout are unchanged — `unsafe`, effective marks, `opaque_pointer`, and normalized source clauses) so any `#[link_name]` rename, reached-type definition change, or contract-only clause/mark edit invalidates the digest even when the wrapper ABI is byte-identical.
  - Keep all four fields purely additive so they compose cleanly with [`/quest/m2/contract-list-v2-closure-and-weak-unknown.md`](/quest/m2/contract-list-v2-closure-and-weak-unknown.md) regardless of merge order, and document them in [`rattle/docs/CONTRACTS-JSON.md`](/rattle/docs/CONTRACTS-JSON.md).
- **2. Preserve mark non-inheritance, `from_macro` fail-closed semantics, and deterministic ordering:**
  - Verify and pin that crate-level marks (`#![total]`, `#![never_panics]`, `#![unconfined]`) are **never** inherited onto `extern` block declarations (per [`rattle/compiler/backend/abi/ffi/README.md:165`](/rattle/compiler/backend/abi/ffi/README.md#L165): *"the crate's own marks don't apply"* — only explicit item-level marks on the `extern "C"` declaration apply), and correct [`rattle/docs/CONTRACTS-JSON.md:44`](/rattle/docs/CONTRACTS-JSON.md#L44) (which currently states *"The crate's marks hold for it too"* without noting the foreign-function exception) so the documented schema matches the prover.
  - Fail closed on `from_macro: true` `extern "C"` imports (matching [`rattle/compiler/proving/prover/src/theorem/foreign.rt:161`](/rattle/compiler/proving/prover/src/theorem/foreign.rt#L161), which rejects macro-generated foreign imports in conditional verdicts): surface `from_macro` explicitly and refuse macro-generated imports in the C-import validation/aggregation path rather than silently accepting them.
  - Order emitted records deterministically by `(path, item_id)` and fail closed on duplicate/conflicting `ItemId` or ambiguous symbol bindings.
- **3. Transitive dependency C-import surfacing (without `.rti` bloat):**
  - Support surfacing transitive dependency `extern "C"` imports cleanly across multi-crate builds (either accepting dependency `contract-list` manifests / `.contracts` inputs in `rattle contract-list` to emit transitive reachable C-import declarations, or providing a dedicated fail-closed manifest merge/check step keyed by reachable MIR `ItemId`s — avoiding any `.rti` schema bloat in [`rattle/compiler/driver/src/imports.rt:602-613`](/rattle/compiler/driver/src/imports.rt#L602-L613)).
  - Fail closed if a reachable foreign `ItemId` has no matching import declaration metadata.
- **4. Two-import regression tests & 5-stage bootstrap migration gate:**
  - Extend [`rattle/tests/unproved/contract_list.sh`](/rattle/tests/unproved/contract_list.sh), [`rattle/tests/unproved/contract_list/src/lib.rt`](/rattle/tests/unproved/contract_list/src/lib.rt), and [`expected.jsonl`](/rattle/tests/unproved/contract_list/expected.jsonl) with a two-import regression suite verifying:
    1. Renaming `#[link_name]` on an `extern "C"` import with identical wrapper ABI changes `link_name` and `contract_hash`.
    2. Editing only a contract clause, item mark (`requires`/`ensures`/`#[total]`/`#[opaque_pointer]`), or reached `#[repr(C)]` struct field order (same path, clause text, and layout) changes `contract_hash`.
    3. Transitive dependency `extern "C"` imports are surfaced deterministically and missing declarations fail closed.
    4. Crate-level `#![total]` / `#![never_panics]` marks do not leak onto `extern "C"` imports.
    5. Macro-generated (`from_macro: true`) `extern "C"` imports fail closed.
  - **5-stage bootstrap trigger ([`AGENTS.md`](/AGENTS.md)):** Because `rattle/compiler/cli/**` changes, run a pre-change seeded 5-stage `./bootstrap.sh <seed>` confirming byte-identical `stage4 == stage5` on `x86_64-linux`, document schema/CLI notes in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md), and pass `quest test --tier gate` (`//library/core..std`, `//compiler:proved`, `//compiler:verdicts`).

## Closes

- [#258](https://github.com/kixel-ai/rattle/issues/258)

## Related

- [Upgrade contract-list to v2 public-contract closure and emit structured weak-contract Unknown outcomes](/quest/m2/contract-list-v2-closure-and-weak-unknown.md) - sibling `contract-list` schema quest (coordinate additive fields in `contract_list.rt` and `contract_list/functions.rt`)

## Hosts

- linux
- x86_64 - runs pre-change seeded 5-stage bootstrap (`rattle/compiler/cli/**` modified) and proves `//library/core..std`, `//compiler:proved`, and `//compiler:verdicts`
