# [M] Phase 2: Implement typed conversion, Π/records with η, and cubical Kan operations in antt-kernel

## Goal

Extend Phase 1's wire reader, bounded arena, and universe/cofibration normalizer in `rattle/compiler/antt-kernel/` ([`/quest/m3/proved-native-rattle-antt-kernel.md`](/quest/m3/proved-native-rattle-antt-kernel.md)) with the core cubical evaluator, typed conversion (`Π`, records with η, extension types, V types, composites, universes, cofibrations), and Kan operations (`coe`, `hcom`, `com`, `cap`)—all zero-axiom, `#[never_panics]`, bounded-step native Rattle matching [`antt/kernels/proved/kernel/src/{eval.rs,conv.rs,kan.rs,kan_type.rs,type_of.rs}`](/antt/kernels/proved/kernel/src/) on the non-inductive core subset.

Non-goals: indexed/higher inductive eliminators (and `Id`, which AnTT declares as an indexed family), rewrite/iota rules, native numerals, and full module/declaration admission (owned by Phase 3, [`/quest/m3/proved-native-rattle-antt-kernel-inductives.md`](/quest/m3/proved-native-rattle-antt-kernel-inductives.md)), or the mechanized AnTT soundness proof and Rust FFI retirement (owned by Phase 4, [`/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md`](/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md)).

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` vision backlog audit; split along Phase 1's Phase 2/Phase 3 seam after round-1 review): ✅ keep Phase 2 honestly sized `[M]` by scoping it to evaluation, typed conversion (`Π`/records/η/extension and V types), and Kan operations (`coe`/`hcom`/`com`/`cap`), leaving inductive eliminators and full admission to Phase 3 (rejected: bundling the entire remaining ~20k-line kernel into one `[M]` quest).

- **1. Core evaluator, typed conversion, and Kan operations (`rattle/compiler/antt-kernel/src/`):**
  - Implement and prove memory safety + `#[never_panics]` + bounded resource/step metering across:
    - Closure/value evaluation and structural/typed η-conversion (`Π`, records, extension types (paths among them), V types, composites, universes, cofibrations), mirroring [`antt/kernels/proved/kernel/src/{eval.rs,conv.rs,type_of.rs}`](/antt/kernels/proved/kernel/src/).
    - Cubical Kan operations (`coe`, `hcom`, `com`, `cap`) for `Π`, records, extension types, V types, composites and universes, mirroring [`antt/kernels/proved/kernel/src/{kan.rs,kan_type.rs}`](/antt/kernels/proved/kernel/src/).
- **2. Differential conformance on core fixtures:**
  - Extend `antt-kernel-check` to check core (`Π`/record/extension/V/Kan, non-inductive) wire declarations and run differential conformance tests against `antt/kernels/proved` and `antt/kernels/judge` (including negative type/conversion/Kan attack fixtures). Take `antt/kernels/proved` as the reference and assert that both accept or both refuse, with zero panics. The kernels count steps in their own ways, so list each text where either meets a limit, and allow it. Compare with `antt/kernels/judge` too, and allow only the differences that [`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md) documents, each listed by name.
- **3. Verification:**
  - Prove `//compiler/antt-kernel/...` (`bazel test`, zero axioms, zero `unproved` modules) and pass `quest test --tier gate` on `x86_64-linux`.

## Required

- [Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold](/quest/m3/proved-native-rattle-antt-kernel.md) - provides the wire reader, arena, universe/cofibration normalizer, and `antt-kernel-check` harness

## Related

- [Phase 3: Implement inductive eliminators and full declaration admission in antt-kernel](/quest/m3/proved-native-rattle-antt-kernel-inductives.md) - follow-up Phase 3 completing 100% parity with `antt/kernels/proved`
- [Phase 4: Prove antt-kernel soundness in AnTT and retire Rust kernel FFI in rattle](/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md) - follow-up Phase 4 adding the in-tree soundness proof and retiring Rust kernel FFI axioms

## Hosts

- linux
- x86_64 - proves `//compiler/antt-kernel/...` and runs differential conversion/Kan conformance against `kernels/proved` and `kernels/judge`
