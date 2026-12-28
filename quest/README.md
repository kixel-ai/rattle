# Quests

## Goal

Own and evolve `kixel-ai/rattle` (forked from frozen `anthropics/rattle` `3237c1496`) as the compiler, proof assistant (AnTT), and standard library powering [`kixel-ai/rattle2`](https://github.com/kixel-ai/rattle2) (`snek`) and our Rattle-first repositories (`moq`, `kodecs`, `klaw`):

- **Verification & bootstrap guardrails first (`m0`):** Keep the repo lean (drop `antt/mathlib`), gate changes locally via path-scoped `quest.toml` checks, close PR #6's verification/bootstrap debt, and require full re-proving on compiler edits.
- **Fast proving & real CI (`m1`):** Land selectively triaged, fully re-proved proving/CLI/encoding speedups from `origin/perf`, profile/optimize AnTT's proving and caching hot paths, and adopt verified community AnTT speedups ([`anthropics/rattle#105`](https://github.com/anthropics/rattle/pull/105), [`anthropics/rattle#98`](https://github.com/anthropics/rattle/pull/98), `openrattleorg/rattle#488`).
- **Hardened soundness, prover scaling, agent DX, verified O3 & `io_uring` (`m2`):** Close AnTT's open `F` cache/elaborator soundness bugs, compiler contract-pattern (`KD-007`/`KD-008`) & lifetime soundness holes, and AnTT deserialization/security bugs; land community prover RAM/GAT scaling, tactic/refusal ergonomics, and agent-first weak-contract/JSON CLI tooling; finish parked O3 `origin/perf` re-proving and Linux `io_uring`.
- **Standalone distribution (`m3`):** Publish standalone pre-compiled per-arch `rattle` + `stdlib` GitHub Releases usable without `snek` once `rattle2`'s multi-arch build pipeline stabilizes (waits on `rattle2`; does not gate `m4`).
- **Additive native stdlib, runtime hardening & FFI (`m4`):** Land strictly zero-axiom proved native-`.rt` additions from the community audit (independent of `m3`): `library/heap` VMA/reuse & `std::net` DNS/O3 hardening, `Condvar::wait_timeout` + strengthened `core`/`std` contracts, `#[repr(C)]`/`packed`/`include_bytes!` + native parser fixes, and proved AVX-512 IFMA/VBMI/VBMI2 `asm fn` instructions.

Non-goals:
- Writing a formally verified non-x86-64 processor model or backend inside `rattle/compiler/backend` (off-x86-64 uses `rattle2`'s `mir2llvm` + `rattle/bootstrap/build-static.sh`).
- Native Windows proving.
- Rust-dialect (`.rs`) compatibility work or bundled web/UI/GPU app stacks (`rattle2/VISION.md` commits to native `.rt` -> MIR only).
- Merging unverified compiler, stdlib, or O3 backend patches (including unmodeled `volatile` or `std::process`) without full proving and zero new axioms.
- Removing `x86-model/` (14 MB; `rattle/logic/linux/table/model.lock` and `rattle/bootstrap/mounts/generate.sh` directly depend on `x86-model/x86/antt` and `x86-model/x86-user/antt`).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`):
- ✅ Active owned fork with verification guardrails aligned with `rattle2/VISION.md` (own `kixel-ai/rattle`, invest in compiler/AnTT/stdlib speed and features, gated on proving and bootstrap hygiene first; rejected: freezing `kixel-ai/rattle` as a thin enabler-only fork).
- ✅ Initialize `quest/` and `quest.toml` directly in `kixel-ai/rattle` so fork work is planned, reviewed, and gated as Quest PRs here (rejected: keeping `kixel-ai/rattle` quest-free with GitHub Issues only).
- ✅ Triage `origin/perf` selectively: stage proving/CLI/encoding/interpreter wins in `m1` with full re-proving, and hold O3 codegen commits (`assign.rt`, `expand`, `simplify`, `emit`) behind separate proof verification in `m2` (rejected: dropping `origin/perf`; merging all 14 commits unverified).
- ✅ Drop `antt/mathlib/` (389 MB / 48% of the working tree) in a dedicated commit preserving `3237c1496` ancestry (rejected: keeping `antt/mathlib/` as a benchmark).
- ✅ Sequence milestones as `m0` hygiene/guardrails -> `m1` proving & CLI speed -> `m2` soundness/security/prover scaling/agent DX & parked O3 -> `m3` standalone pre-compiled releases ([`kixel-ai/rattle#8`](https://github.com/kixel-ai/rattle/issues/8), waiting on `rattle2`'s multi-arch pipeline) -> `m4` additive native stdlib/runtime/FFI (independent of `m3`, so `m4` runs whenever `m3` is waiting; rejected: soundness-first in `m1`, closing `#8` as out-of-scope).
- ✅ Adopt all three native-Rattle tracks from the 2026-12-27 community fork/PR audit (Soundness & security + Prover scaling & agent DX + Native stdlib/heap/FFI) across `m1`/`m2`/`m4`, excluding Rust-dialect `.rs` compatibility, extra verified ISA backends, and bundled web/UI stacks (rejected: soundness-only; soundness+DX without stdlib/FFI; dropping).
- ✅ Land verified community AnTT speedups ([`anthropics/rattle#105`](https://github.com/anthropics/rattle/pull/105) 243x `antt/judge`, [`anthropics/rattle#98`](https://github.com/anthropics/rattle/pull/98) `antt-appendvec`, `openrattleorg/rattle#488` SCC/parallel prelude) as a separate parallel `[M]` quest in `m1` so they do not collide with active PR `#19` (rejected: deferring to `m2`; relying solely on PR `#19`'s profiler).
- ✅ Restrict additive stdlib/language/FFI quests strictly to zero-axiom proved additions (`Condvar::wait_timeout`, `heap`/DNS/O3/bounds fixes, `core`/`std` contracts, `include_bytes!`, `#[repr(C)]`/`packed`, AVX-512 IFMA/VBMI/VBMI2 `asm fn` support), deferring unmodeled `volatile` zeroization ([`anthropics/rattle#1773`](https://github.com/anthropics/rattle/issues/1773)), `std::process` ([`anthropics/rattle#1768`](https://github.com/anthropics/rattle/issues/1768)), and a native-Rattle proof checker spike (rejected: adding modeled `volatile`/`std::process` now; adding a native-Rattle proof checker spike now; skipping all stdlib/FFI).

### Milestones

- `m0`: Foundational hygiene, `quest.toml` verification gates, and PR #6 compiler/bootstrap catch-up
- `m1`: Proving, CLI, encoding/interpreter, 32-bit, batched UDP, and AnTT speedups for real CI
- `m2`: AnTT & compiler soundness/security hardening, prover scaling, agent DX, parked `origin/perf` O3 codegen, and Linux `io_uring`
- `m3`: Standalone pre-compiled `rattle` + `stdlib` GitHub Releases ([`kixel-ai/rattle#8`](https://github.com/kixel-ai/rattle/issues/8))
- `m4`: Additive proved native stdlib, runtime/heap/net hardening, FFI ergonomics, and AVX-512 `asm fn` instructions (independent of `m3`)
