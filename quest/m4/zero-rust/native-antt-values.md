# [M] Build native-Rattle antt-values: NbE evaluator with blanks, conversion, and wire emission

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-values/` replacing [`antt-values`](/antt/crates/antt-values/Cargo.toml) (`44` `.rs` files, ~32.3k non-test LOC, including its `unsafe` `src/raw.rs` mmap tables) — delivering normalization-by-evaluation (NbE) with blanks/metavariables, typed conversion, read-back to core terms, on-demand item loading, and core wire emission while **sharing** `rattle/compiler/antt-kernel`'s term, universe-level, cofibration, and safe doubling-slab arena machinery instead of duplicating `antt-judge` or using `unsafe` `mmap`/`madvise`.

Non-goals: duplicating `antt-kernel`'s trusted checker (the kernel remains blank-free and minimal), using `unsafe` raw mmap tables (use `antt-base`'s safe doubling-slab `AppendArena`), or implementing bidirectional unification/refinement (owned by [`/quest/m4/zero-rust/native-antt-refiner-core.md`](/quest/m4/zero-rust/native-antt-refiner-core.md)).

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; added machine-enforced `## Waiting` on PR `#232` Phases 2–3 after PR `#247` round-1 review): ✅ build `antt-values` directly on `antt-base`'s safe `AppendArena` and `antt-kernel`'s shared level/cofibration/Kan/inductive primitives with explicit `Result<T, LimitError>` step/memory budgets — eliminating Rust `antt-values/src/raw.rs`'s `unsafe` UB surface and duplicated kernel tables, and waiting explicitly on PR `#232` Phases 2–3 so `antt-kernel` actually exists to validate emitted items (rejected: unblocking `antt-values` after Phase 1 only; copying `antt-judge` into `antt-values` with a separate `raw.rs`).

- **1. Value domain, closures, and blanks (`value.rt`, `eval.rt`, `blanks.rt`):**
  - Implement semantic values with metavariables/blanks, suspended stuck terms (blocked on unsolved blanks), level/cofibration evaluation sharing `antt-kernel`'s normalizer, cubical Kan operations (`coe`, `hcom`, `com`, `cap`, `V`, `Id`), inductive eliminators, and native `BigNat`/char/string reduction via `antt-base`.
  - Use explicit step/memory/depth budgets (`Result<_, LimitError>`) with zero `unsafe` and zero panics/unwinding.
- **2. Conversion, read-back, on-demand loading, and wire writer (`conv.rt`, `read_back.rt`, `wire_out.rt`):**
  - Implement typed conversion (with η for `Π`, records, and empty types), read-back from values to core terms, on-demand definition loading through `Looks` (recording every read for the cache), and wire emission into `antt-kernel`'s checked wire format.
- **3. Differential conformance & benchmark:**
  - Differentially test evaluation, conversion, read-back, and emitted wire bytes against Rust `antt-values` across `antt/lib`, `antt/port`, and `rattle/logic` (checking `antt-kernel` accepts 100% of emitted wire items), and record throughput/RSS vs Rust `antt-values`.
- **4. Verification:**
  - Prove `//compiler/antt-values/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Waiting

- kixel-ai/rattle: PR `#232` lands Phases 2–3 of the native-Rattle proof kernel (`proved-native-rattle-antt-kernel-checker.md` and `proved-native-rattle-antt-kernel-inductives.md`), then wire both into `## Required` (check with `gh pr view -R kixel-ai/rattle 232 --json state`)

## Required

- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m3/proved-native-rattle-antt-kernel.md) - provides shared core wire, level, and cofibration primitives (plus PR `#232` Phases 2–3 via `## Waiting`)
- [Build native-Rattle antt-terms and antt-formats: unified session arena, whole-binary cache stamp, and .oantt layouts](/quest/m4/zero-rust/native-antt-terms-and-formats.md) - provides session term/globals tables and `Prim` definitions

## Related

- [Build native-Rattle antt-refiner-core: bidirectional typing, Miller unifier, and instance search](/quest/m4/zero-rust/native-antt-refiner-core.md) - primary consumer of `antt-values`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-values/...` and runs differential evaluation/read-back conformance
