# [M] Phase 3: Implement inductive eliminators and full declaration admission in antt-kernel

## Goal

Complete the native-Rattle cubical kernel in `rattle/compiler/antt-kernel/` atop Phase 2 ([`/quest/m3/proved-native-rattle-antt-kernel-checker.md`](/quest/m3/proved-native-rattle-antt-kernel-checker.md)) by implementing indexed and higher inductive declarations (`Id` among them), data Kan transport (`kan_data`), eliminator/iota checking, rewrite rules, native numerals, and full module/declaration admission matching [`antt/kernels/proved/kernel/src/{kan_data.rs,iota.rs,rewrite.rs,numeral.rs,native.rs,load.rs,open_data.rs}`](/antt/kernels/proved/kernel/src/) 100%—verified differentially across `antt/lib`, `antt/port`, `rattle/logic`, `rattle/bootstrap/recheck/claims/cat.antt`, and AnTT's refused attack corpus with zero axioms and zero `unproved` modules.

Non-goals: mechanizing the cubical metatheory soundness proof in AnTT or retiring the trust in the kernel behind `rattle/compiler/antt/src/facade.rt` (owned by Phase 4, [`/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md`](/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md)), or rewriting `antt-elab` in Rattle.

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit; split cleanly along Phase 1's Phase 2/Phase 3 seam after round-1 review): ✅ isolate indexed/higher inductive eliminators, data Kan transport, native ops, and full declaration admission as Phase 3 so it remains an honestly scoped `[M]` quest bringing `antt-kernel` to 100% `kernels/proved` parity ahead of Phase 4's soundness proof (rejected: combining Phases 2 and 3 into one oversized quest).

- **1. Inductives, data Kan, iota/rewrites, native numerals, and full admission (`rattle/compiler/antt-kernel/src/`):**
  - Implement and prove memory safety + `#[never_panics]` + bounded resource/step metering for indexed/higher inductive declarations, positivity/endpoint checks, `kan_data`, `iota` eliminators, `rewrite` rules, native numerals/ops, and full module/declaration loading and admission mirroring [`antt/kernels/proved/kernel/src/`](/antt/kernels/proved/kernel/src/).
- **2. Full 100% differential parity & benchmarks:**
  - Run `antt-kernel-check` end-to-end across `antt/lib`, `antt/port`, `rattle/logic`, `rattle/bootstrap/recheck/claims/cat.antt`, and AnTT's refused/soundness attack corpus. Take `antt/kernels/proved` as the reference and assert that both accept or both refuse, with zero panics or axioms. The kernels count steps in their own ways, so list each text where either meets a limit, and allow it. Compare with `antt/kernels/judge` too, and allow only the differences that [`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md) documents, each listed by name.
  - Record throughput and peak RSS benchmarks vs `kernels/proved` and `kernels/judge`.
- **3. Verification:**
  - Prove `//compiler/antt-kernel/...` (`bazel test`, zero axioms, zero `unproved` modules) and pass `quest test --tier gate` on `x86_64-linux`.

## Required

- [Phase 2: Implement typed conversion, Π/records with η, and cubical Kan operations in antt-kernel](/quest/m3/proved-native-rattle-antt-kernel-checker.md) - provides core evaluation, typed conversion, and Kan operations (`coe`/`hcom`/`com`/`cap`)

## Related

- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m3/proved-native-rattle-antt-kernel.md) - Phase 1 wire reader and arena foundation
- [Phase 4: Prove antt-kernel soundness in AnTT and retire Rust kernel FFI in rattle](/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md) - follow-up Phase 4 adding the in-tree soundness proof and retiring Rust kernel FFI axioms

## Hosts

- linux
- x86_64 - proves `//compiler/antt-kernel/...` and runs full differential recheck parity against `kernels/proved` and `kernels/judge`
