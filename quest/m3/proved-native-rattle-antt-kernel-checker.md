# [M] Phase 2: Implement full cubical typechecker in proved native-Rattle antt-kernel

## Goal

Extend Phase 1's wire reader, bounded arena, and universe/cofibration normalizer in `rattle/compiler/antt-kernel/` ([`/quest/m3/proved-native-rattle-antt-kernel.md`](/quest/m3/proved-native-rattle-antt-kernel.md)) into a complete, zero-axiom, `#[never_panics]` native-Rattle cubical dependent typechecker—covering typed conversion, `Π`/records with η, `Id`/`coe`/`hcom`/`com`/`cap`, indexed and higher inductive eliminators, and full declaration/module admission matching [`antt/kernels/proved/kernel/src/`](/antt/kernels/proved/kernel/src/) 100%—verified differentially across `antt/lib`, `antt/port`, `rattle/logic`, and negative attack fixtures via `recheck.sh`.

Non-goals: mechanizing the cubical metatheory soundness proof in AnTT or retiring `rattle/compiler/antt/src/facade.rt`'s 127 `extern "Rust"` FFI functions (owned by Phase 3, [`/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md`](/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md)), or rewriting `antt-elab` in Rattle.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit): ✅ track Phase 2 of [`VISION.md`](/VISION.md)'s native-Rattle proof-kernel self-hosting bet as a concrete `m3` quest gated on Phase 1 so the roadmap from wire reader to full verified checker is explicit (rejected: leaving Phases 2–3 only as prose bullets inside Phase 1's plan).

- **1. Core cubical evaluation, conversion, and typing (`rattle/compiler/antt-kernel/src/`):**
  - Implement and prove memory safety + `#[never_panics]` + bounded resource/step metering across:
    - Closure/value evaluation, structural and typed η-conversion (`Π`, records, `Id`, universes, cofibrations).
    - Cubical Kan operations (`coe`, `hcom`, `com`, `cap`, `hcomp`/gluing/data transport) mirroring [`antt/kernels/proved/kernel/src/{kan.rs,kan_type.rs,kan_data.rs,eval.rs,conv.rs}`](/antt/kernels/proved/kernel/src/).
    - Indexed/higher inductive declarations, eliminator checking, rewrite/iota reduction, native numeral/arithmetic rules, and full module/declaration admission (`load.rs`, `check.rs`, `native.rs`).
- **2. Differential 100% parity against `antt/kernels/proved` and `antt/kernels/judge`:**
  - Wire the full checker into `antt-kernel-check` and run end-to-end rechecking across `antt/lib`, `antt/port`, `rattle/logic`, `rattle/bootstrap/recheck/claims/cat.antt`, and AnTT's refused/soundness attack corpus, asserting 100% verdict agreement (`ok` / `refuse` / `limit`) and zero panics or axioms.
  - Record throughput and peak RSS benchmarks vs `antt/kernels/proved` and `antt/kernels/judge` (if individual sub-components push complexity past `[M]`, split inductive eliminators cleanly into a sibling `[M]` quest).
- **3. Verification:**
  - Prove `//compiler/antt-kernel/...` (`bazel test`, zero axioms, zero `unproved` modules) and pass `quest test --tier gate` on `x86_64-linux`.

## Required

- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m3/proved-native-rattle-antt-kernel.md) - provides the wire reader, arena, universe/cofibration normalizer, and `antt-kernel-check` harness

## Related

- [Phase 3: Prove antt-kernel soundness in AnTT and retire Rust kernel FFI in rattle](/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md) - follow-up quest adding the in-tree soundness proof and retiring Rust kernel FFI axioms

## Hosts

- linux
- x86_64 - proves `//compiler/antt-kernel/...` and runs full differential recheck parity against `kernels/proved` and `kernels/judge`
