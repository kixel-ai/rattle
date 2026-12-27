# Quests

## Goal

Own and evolve `kixel-ai/rattle` (forked from frozen `anthropics/rattle` `3237c1496`) as the compiler, proof assistant (AnTT), and standard library powering [`kixel-ai/rattle2`](https://github.com/kixel-ai/rattle2) (`snek`) and our Rattle-first repositories (`moq`, `kodecs`, `klaw`):

- **Verification & bootstrap guardrails first (`m0`):** Keep the repo lean (drop `antt/mathlib`), gate changes locally via path-scoped `quest.toml` checks, close PR #6's verification/bootstrap debt, and require full re-proving on compiler edits.
- **Fast proving & real CI (`m1`):** Land selectively triaged, fully re-proved proving/CLI/encoding speedups from `origin/perf` and profile/optimize AnTT's proving and caching hot paths.
- **Hardened soundness & verified O3 (`m2`):** Close AnTT's open `F` cache and elaborator soundness bugs from [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md), and re-prove (or explicitly drop) the remaining parked O3 codegen commits from `origin/perf`.
- **Standalone distribution (`m3`):** Publish standalone pre-compiled per-arch `rattle` + `stdlib` GitHub Releases usable without `snek` once `rattle2`'s multi-arch build pipeline stabilizes.

Non-goals:
- Writing a formally verified non-x86-64 processor model or backend inside `rattle/compiler/backend` (off-x86-64 uses `rattle2`'s `mir2llvm` + `rattle/bootstrap/build-static.sh`).
- Native Windows proving.
- Merging unverified compiler or O3 backend patches without re-proving `//compiler:proved` and `//compiler:verdicts`.
- Removing `x86-model/` (14 MB; `rattle/logic/linux/table/model.lock` and `rattle/bootstrap/mounts/generate.sh` directly depend on `x86-model/x86/antt` and `x86-model/x86-user/antt`).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`):
- ✅ Active owned fork with verification guardrails aligned with `rattle2/VISION.md` (own `kixel-ai/rattle`, invest in compiler/AnTT/stdlib speed and features, gated on proving and bootstrap hygiene first; rejected: freezing `kixel-ai/rattle` as a thin enabler-only fork).
- ✅ Initialize `quest/` and `quest.toml` directly in `kixel-ai/rattle` so fork work is planned, reviewed, and gated as Quest PRs here (rejected: keeping `kixel-ai/rattle` quest-free with GitHub Issues only).
- ✅ Triage `origin/perf` selectively: stage proving/CLI/encoding/interpreter wins in `m1` with full re-proving, and hold O3 codegen commits (`assign.rt`, `expand`, `simplify`, `emit`) behind separate proof verification in `m2` (rejected: dropping `origin/perf`; merging all 14 commits unverified).
- ✅ Drop `antt/mathlib/` (389 MB / 48% of the working tree) in a dedicated commit preserving `3237c1496` ancestry (rejected: keeping `antt/mathlib/` as a benchmark).
- ✅ Sequence milestones as `m0` hygiene/guardrails -> `m1` proving & CLI speed -> `m2` AnTT soundness/cache hardening & parked O3 `origin/perf` re-proving -> `m3` standalone pre-compiled releases (`#8`, waiting on `rattle2`'s multi-arch pipeline; rejected: soundness-first in `m1`, closing `#8` as out-of-scope).

### Milestones

- `m0`: Foundational hygiene, `quest.toml` verification gates, and PR #6 compiler/bootstrap catch-up
- `m1`: Proving, CLI, encoding/interpreter, and AnTT hotspot speedups for real CI
- `m2`: AnTT cache/elaborator soundness hardening and parked `origin/perf` O3 codegen re-proving
- `m3`: Standalone pre-compiled `rattle` + `stdlib` GitHub Releases ([`kixel-ai/rattle#8`](https://github.com/kixel-ai/rattle/issues/8))
