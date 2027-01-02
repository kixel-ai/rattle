# TCB burn-down, Rust-dialect deletion, surface-to-MIR semantics, and native-Rattle AnTT kernel

## Goal

Execute [`VISION.md`](/VISION.md)'s core long-term TCB elimination bets ahead of lower-priority stdlib ergonomics and standalone distribution: permanently delete `#![dialect(Rust)]` and `lang/rust` from the compiler, reference, and stdlib; burn all 12 remaining `unproved` stdlib modules down to zero with a mechanical `//library/...` ban; begin formalizing core native-Rattle surface-to-typed-body elaboration semantics (composing with `body/specs/Lowering.antt`'s proved lowering to MIR); and build, verify, and prove the native-Rattle AnTT core kernel (`rattle/compiler/antt-kernel/`) through Phases 1–4 (wire/arena → conversion/Kan → inductives/admission → open in-tree soundness proof & `rattle` checking its verdicts through that kernel, which ends the trust in the Rust one behind `facade.rt`).

Non-goals: preserving Rust-dialect (`.rs`) compatibility, leaving `unproved` stdlib escape hatches in place, or keeping AnTT's Rust kernel permanently inside `rattle`'s TCB.
