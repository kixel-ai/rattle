# [M] Build a proved native-Rattle AnTT core kernel crate with dual-kernel conformance tests

## Goal

Lay the first verified foundation for retiring `rattle`'s unverified Rust TCB (142 `extern "Rust"` FFI axioms in [`rattle/compiler/antt/src/facade.rt:11`](/rattle/compiler/antt/src/facade.rt#L11), `antt/kernels/judge`, and upstream's unpublished Lean kernel proof) by implementing AnTT's core term representation, wire reader, typed conversion, and declaration-checking kernel ([`antt/docs/kernel/theory.md`](/antt/docs/kernel/theory.md), [`antt/docs/kernel/wire.md`](/antt/docs/kernel/wire.md)) as a standalone, zero-axiom proved native-`.rt` crate (`rattle/compiler/antt-kernel/`), verified for memory safety, panic/overflow-freedom, and differential verdict equivalence against both `antt/kernels/judge` and `antt/kernels/proved` across `antt/lib`, `antt/port`, and `rattle/logic`.

Non-goals: replacing `antt/crates/antt-elab` or removing `rattle/bootstrap/image` in this first phase, mechanizing the full cubical metatheory/soundness model in the same PR (follow-up quest built directly on this proved crate's AnTT specs), or altering `antt/kernels/judge` or `antt/kernels/proved` semantics.

## Plan

Decided 2026-12-29 (maintainer, `/quest-plan`): ✅ commit to self-hosting AnTT's kernel in proved native Rattle with an open in-tree soundness proof in [`VISION.md`](/VISION.md) and seed this concrete `[M]` `m4` quest to build and differentially verify the core native-Rattle kernel crate first (rejected: leaving the Rust kernel and unpublished upstream Lean proof as permanent unverified TCB; trying to rewrite the entire 410k-line elaborator in one shot).

- **Specify the core kernel data model & wire interface in AnTT (`rattle/compiler/antt-kernel/{specs,src}/`):**
  - Mirror the minimal kernel boundary in [`antt/docs/kernel/wire.md`](/antt/docs/kernel/wire.md) and [`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md) (~20–23k lines across Rust `kernels/proved` and `kernels/judge`, with zero `unsafe` needed in the core checker): term/arena tables, universe levels, cofibrations (`𝕀`/`𝔽`), `coe`/`hcom`/`com`/`cap`, `Id`, Π/records with η, indexed/higher inductive eliminators, and explicit step/memory bounds.
  - Prove full memory safety, arithmetic overflow-freedom (`#[never_panics]` with explicit `Result`/limit returns, avoiding Rust's external `overflow-checks = true` profile assumption), and deterministic declaration admission in zero-axiom native Rattle.
- **Standalone driver & dual-kernel differential conformance oracle:**
  - Expose a minimal `antt-kernel-check` proved binary (`rattle_binary` with a non-vacuous claim and zero foreign axioms) that ingests checked `.oantt` / core wire streams from `antt-core`'s format and returns `accept`/`refuse`/`limit`.
  - Run a differential conformance harness comparing `antt-kernel-check` against `antt/kernels/proved` (the primary soundness reference — requiring 100% agreement on every `accept`/`refuse` within limits and zero false accepts relative to `kernels/proved`) and against `antt/kernels/judge` (matching on every positive corpus item in `antt/lib`, `antt/port`, and `rattle/logic`, with an explicit documented allowlist for the known annotation/limit differences between `kernels/proved` and `kernels/judge` described in [`antt/docs/kernel/proved.md`](/antt/docs/kernel/proved.md)).
- **Document the next phase toward full self-hosting:**
  - Record exact throughput/RSS numbers vs `kernels/judge` and `kernels/proved`, and document the clean follow-up interfaces for (1) mechanizing the kernel's semantic soundness theorem in AnTT over `rattle/compiler/antt-kernel/specs/` and (2) wiring the proved kernel into `rattle` to begin eliminating `rattle/compiler/antt/src/facade.rt`'s 142 `extern "Rust"` axioms.
- **Verification:**
  - Prove `//compiler/antt-kernel/...` (`bazel test`, zero axioms, zero `unproved` modules, independent `recheck.sh` `KERNEL=both` smoke on `antt-kernel-check`).
  - Run the dual-kernel differential conformance suite over `antt/lib`, `antt/port`, `rattle/logic`, and negative fixtures, and confirm `quest test --tier gate` stays green.

## Related

- [Add frontend/backend and x86-model differential oracles plus automated recheck.sh KERNEL=both](/quest/m2/frontend-backend-differential-oracles-and-recheck.md) - provides the automated `recheck.sh` `KERNEL=both` harness used to independently recheck `antt-kernel-check`
- [Ship decoupled AnTT worker for sub-2-minute edit-to-proof dev loops](/quest/m1/decoupled-antt-worker.md) - shrinks the FFI/process boundary around AnTT ahead of self-hosting
- [Close quest.toml verification blind spots and mechanize AnTT profile invariants](/quest/m1/close-quest-toml-gates-and-kernel-assertions.md) - mechanizes current Rust kernel invariants while the native-Rattle kernel is built

## Hosts

- linux
- x86_64 - proves `//compiler/antt-kernel/...` and runs dual-kernel conformance against `kernels/judge` and `kernels/proved`
