# [M] Port proved heap free-run cache, faster two_way search, library/half, KeyedRefCell, and bit-rotation lemmas

## Goal

Port six self-contained, strictly zero-axiom, proved native-`.rt` standard-library performance and capability additions: (1) `library/heap` per-segment page free-run cache (~2× faster cross-thread drops) and `bin_of` `IsSmallestBin`, (2) faster proved `two_way` string search (32-byte stride, 0.5–1.3× Rust), (3) `Vec::extend_from_slice` inline fast path for ≤3 elements, (4) proved `library/half` (`f16` and `bf16` exact IEEE conversions for `kodecs`/ML), (5) `core::cell::KeyedRefCell` (complementing `KeyedMutex`), and (6) proved arbitrary-width bitwise rotation lemmas in `rattle/library/core/specs/Lemmas/Numbers/Bits.antt`.

Non-goals: duplicating `library/heap` VMA pressure / 1.5–2 MiB page-reuse fixes (already merged in PR `#33`), adding new axioms or `unproved` modules, or adding Rust-dialect (`.rs`) compatibility shims.

## Plan

Decided 2026-12-31 (maintainer, `/quest-plan` community audit wave 2): ✅ split stdlib wave 2 into two cleanly disjoint `[M]` `m4` quests — this quest owns stdlib performance, `library/half`, `KeyedRefCell`, and bitwise-rotation lemmas, while [`/quest/m4/proved-stdlib-partial-eq-and-contracts-wave2.md`](/quest/m4/proved-stdlib-partial-eq-and-contracts-wave2.md) owns `PartialEq` `total_if` and additive `core`/`alloc`/`std` contract strengthenings.

- **Proved `library/heap` & `core`/`alloc` perf improvements ([`rattle/library/heap`](/rattle/library/heap)):**
  - Port `openrattleorg/rattle#8929` `0db50880` (Apache-2.0): per-segment page free-run cache in `library/heap` (~2× faster cross-thread drops of 64 B / 448 B blocks, fully proved) and `84ac0160` (`bin_of` proved `IsSmallestBin`).
  - Port `openrattleorg/rattle#8929` `f53c55b8` (Apache-2.0): faster proved `two_way` string search (32-byte stride + less-common second needle byte, bringing `str::contains` from 2.3× Rust down to 0.5–1.3× Rust, fully proved).
  - Port `cykaan/rattle-tr` `ba547293` (Apache-2.0): `Vec::extend_from_slice` inline fast path for ≤3 elements.
- **New proved stdlib primitives (`library/half`, `KeyedRefCell`, `Numbers/Bits.antt`):**
  - Port `openrattleorg/rattle#8929` `b85fa30f` (Apache-2.0): proved `library/half` (`f16` and `bf16` conversions — ~196 LOC `.rt` + ~107 LOC `.antt`, exact IEEE subnormals, round-ties-to-even, and NaN payload preservation, zero axioms). Wire cleanly into `rattle/library/` and `quest.toml`/`scripts/rattle-proofs.sh` library target lists so it is proved on every gate run.
  - Port `openrattleorg/rattle#8929` `24f9643d` (Apache-2.0): [`rattle/library/core/src/cell`](/rattle/library/core/src/cell) `KeyedRefCell` (closure-lending keyed interior mutability complementing `KeyedMutex` from PR `#137`).
  - Port `petr-bauch/rattle#7` (`3bea7f92`, Apache-2.0): proved arbitrary-width bitwise rotation lemmas in [`rattle/library/core/specs/Lemmas/Numbers`](/rattle/library/core/specs/Lemmas/Numbers) (`Bits.antt`: `ror_eq_rotl`, `rotl_eq_or_shifts`, `rotate_left_eq_rotl`, `rot_sum_lt`, `rotl_spec_lt`), and place the `get_or_of_get_elem?_eq_some` list helper lemma in [`rattle/library/core/specs/Lemmas/Lists.antt`](/rattle/library/core/specs/Lemmas/Lists.antt) (not `antt/lib/native`, keeping this PR purely library-scoped so cached-compiler `tier = pr` works with zero AnTT rebuild).
- **Provenance & verification:**
  - Record full Apache-2.0 provenance (source repo, PR/commit SHA, original author) in both commit messages and [`rattle/library/PORTS.md`](/rattle/library/PORTS.md) (including rows for `library/heap`, `library/half`, `two_way`, `KeyedRefCell`, `Vec::extend_from_slice`, `Bits.antt`, and `Lists.antt`).
  - Add proved unit/verdict tests for `library/half` (subnormals, ties-to-even, infinities, NaN payloads), `KeyedRefCell`, `two_way` edge cases, and `Bits.antt` rotation lemmas; confirm zero new axioms or `unproved` modules.
  - Run `quest test --tier pr` and `quest test --tier gate` proving all `//library/*` crates (including `half`), `//compiler:proved`, and `//compiler:verdicts`.

## Related

- [Port proved PartialEq termination and stdlib contracts wave 2](/quest/m4/proved-stdlib-partial-eq-and-contracts-wave2.md) - sibling `m4` stdlib contracts quest

## Hosts

- linux
- x86_64 - proves `//library/*` (including `half`), `//compiler:proved`, and `//compiler:verdicts`
