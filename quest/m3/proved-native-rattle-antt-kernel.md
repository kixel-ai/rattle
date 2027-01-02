# [M] Build Phase-1 proved native-Rattle AnTT wire reader, arena, and conformance scaffold

## Goal

Lay the honestly scoped Phase-1 foundation for ending `rattle`'s trust in an unverified kernel (`antt/kernels/judge`, which [`rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt) calls, and upstream's unpublished Lean kernel proof) by implementing AnTT's core wire reader, bounded term/universe/cofibration arena, and universe/cofibration normalizer ([`antt/docs/kernel/wire.md`](/antt/docs/kernel/wire.md), [`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md)) as a standalone, zero-axiom proved native-`.rt` crate (`rattle/compiler/antt-kernel/`), verified for memory safety, panic/overflow-freedom (`#[never_panics]`), and differential wire/normalization parity against both `antt/kernels/proved` and `antt/kernels/judge` across `antt/lib`, `antt/port`, and `rattle/logic`.

Non-goals: implementing the entire ~20–23k-line cubical dependent type-checker (`coe`/`hcom`/`com`/`cap`, indexed/higher inductive eliminators, η-conversion, full declaration admission) in one PR (those are follow-up `[M]` quests built incrementally on this crate once Phase 1 lands), replacing `antt/crates/antt-elab` or `rattle/bootstrap/image`, or mechanizing the cubical metatheory soundness proof in this phase.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`), rescoped and gated 2026-12-30 (maintainer, `/quest-plan` 24h audit): ✅ rescope this quest from an unblocked 20k-line full-kernel rewrite into an honestly sized `[M]` Phase-1 foundation (wire reader, bounded arena, universe/cofibration normalizer, and dual-kernel conformance scaffold) gated on `m2` AnTT wire/cache hardening and independent `recheck.sh` oracles so `/quest-run` does not burn cycles attempting a full cubical kernel in one PR while the wire format and oracles are still moving (rejected: keeping a 20k-line full-kernel rewrite as an unblocked `[M]` quest; dropping native-Rattle kernel self-hosting from [`VISION.md`](/VISION.md)).

- **Phase-1 core crate (`rattle/compiler/antt-kernel/{specs,src}/`):**
  - Implement and prove the foundational data layer matching [`antt/docs/kernel/wire.md`](/antt/docs/kernel/wire.md) and [`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md) with zero `unsafe`, zero foreign axioms, and `#[never_panics]` explicit `Result`/limit returns (avoiding Rust's external `overflow-checks = true` assumption):
    1. Fail-closed binary wire reader for `antt-core` / `.oantt` streams (matching PR `#49`'s hardened deserialization invariants) rejecting truncated, malformed, or out-of-bounds indices/tags loudly.
    2. Bounded term/declaration arena representation (indices, explicit step/memory caps, deterministic serialization round-trip).
    3. Universe level arithmetic (`max`, `+1`, level-variable substitution) and cofibration (`𝕀`/`𝔽`) normalization and decidable implication checks with proved AnTT specs.
- **Standalone conformance driver (`antt-kernel-check`):**
  - Expose a minimal proved binary (`rattle_binary`, non-vacuous claim, zero foreign axioms) that ingests checked `.oantt` / core wire streams, runs Phase-1 structural validation + level/cofibration checks, and outputs deterministic structured verdicts (`ok`/`refuse`/`limit`).
  - Run a differential conformance harness over `antt/lib`, `antt/port`, `rattle/logic`, and negative/malformed wire fixtures comparing `antt-kernel-check` against `antt/kernels/proved` and `antt/kernels/judge` on wire parsing, structural well-formedness, and negative rejection. Take `antt/kernels/proved` as the reference and assert that both accept or both refuse. The kernels count steps in their own ways, and the proved one reads a heavily shared boundary as a tree, so list each text where either meets a limit, and allow it. Compare with `antt/kernels/judge` too, and allow only the differences that [`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md) documents, each listed by name.
- **Stage follow-up phases explicitly:**
  - Record exact throughput and RSS numbers vs `kernels/proved` and `kernels/judge`, feeding directly into the tracked follow-up `[M]` quests built atop this crate:
    - Phase 2: [`/quest/m3/proved-native-rattle-antt-kernel-checker.md`](/quest/m3/proved-native-rattle-antt-kernel-checker.md) (typed conversion, `Π`/records with η, extension and V types, and `coe`/`hcom`/`com`/`cap`).
    - Phase 3: [`/quest/m3/proved-native-rattle-antt-kernel-inductives.md`](/quest/m3/proved-native-rattle-antt-kernel-inductives.md) (indexed/higher inductive eliminators with `Id`, rewrite/iota, native numerals, and full declaration admission matching `kernels/proved` 100%).
    - Phase 4: [`/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md`](/quest/m3/proved-native-rattle-antt-kernel-soundness-and-ffi.md) (mechanized soundness proof in AnTT and wiring into `rattle`'s verdict checking, to end the trust in the Rust kernel behind `facade.rt`).
- **Verification:**
  - Prove `//compiler/antt-kernel/...` (`bazel test`, zero axioms, zero `unproved` modules, independent `recheck.sh` `KERNEL=both` smoke on `antt-kernel-check`).
  - Run the differential wire/normalization conformance suite over `antt/lib`, `antt/port`, `rattle/logic`, and negative fixtures, and confirm `quest test --tier gate` stays green.

## Required

- [Harden AnTT deserialization, dependencies, symlink escapes, and x86-run sandbox](/quest/m2/antt-deserialization-and-security-hardening.md) - settles fail-closed `.oantt`/wire deserialization rules that Phase 1 must match
- [Add frontend/backend and x86-model differential oracles plus automated recheck.sh KERNEL=both](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) - provides the automated `recheck.sh` `KERNEL=both` harness used to verify `antt-kernel-check`

## Related

- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - mechanizes current Rust kernel invariants while the native-Rattle kernel is built

## Hosts

- linux
- x86_64 - proves `//compiler/antt-kernel/...` and runs differential wire/normalization conformance against `kernels/proved` and `kernels/judge`
