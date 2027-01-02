# [M] Build native-Rattle antt-incremental-cache: .oantt early-cutoff reuse, interfaces, and cache oracles

## Goal

Implement a zero-axiom, `#[never_panics]` native-Rattle crate `rattle/compiler/antt-cache/` replacing `antt-elab`'s incremental caching, artifact persistence, and interface-linking layer (`artifact.rs`, `incr/`, `interface.rs`, `atomic_write.rs`) — delivering declaration-level early-cutoff `.oantt` caching, `.antt-interface` multi-step builds, `--recheck-links`, atomic publication, whole-executable SHA-256 stamp enforcement, and exact transitive axiom tracking verified against the warm-cache vs `--no-cache` and incremental-edit oracles.

Non-goals: project loading or parallel scheduling (owned by [`/quest/m4/zero-rust/native-antt-session-and-scheduler.md`](/quest/m4/zero-rust/native-antt-session-and-scheduler.md)), or CLI/diagnostic formatting.

## Plan

Decided 2027-01-01 (Orchestrator, `/quest-plan` zero-Rust audit; split from `native-antt-session-and-scheduler.md` after PR `#247` round-1 review): ✅ isolate the historically bug-prone `.oantt` incremental cache and `--recheck-links` layer into its own focused `[M]` crate with dedicated cache-soundness oracles so every `m2` cache bug (`C93`/`C104`/`C117`/`C125`) is prevented by construction (rejected: burying incremental cache invalidation inside an 88k-LOC session quest).

- **1. Fail-closed `.oantt` & `.antt-interface` cache engine (`artifact.rt`, `incr.rt`, `interface.rt`):**
  - Implement declaration-level early-cutoff dependency recording (driven by `Looks` reads), whole-executable SHA-256 + embedded-prelude cache stamp checking (from `antt-terms`), atomic temp-file + rename writes, and `--recheck-links` cross-step axiom/interface validation (preserving every fix from `/quest/m2/antt-cache-soundness.md` and [`/quest/m2/compress-proof-interfaces-and-no-cache.md`](/quest/m2/compress-proof-interfaces-and-no-cache.md)).
- **2. Warm-cache vs `--no-cache` & incremental-edit oracles:**
  - Port `incremental_oracle`, `artifact_identity_oracle`, and `one_session_oracle` behavioral checks against `antt-cache` + `antt-session` over `antt/lib`, `antt/port`, and `rattle/logic`, verifying warm-cache verdicts match `--no-cache` 100%, edited modules invalidate all affected dependents, and a modified binary/prelude refuses stale `.oantt` entries fail-closed.
- **3. Verification:**
  - Prove `//compiler/antt-cache/...` (`bazel test`, `0 unproved`, `0` new axioms, `#[never_panics]`) and pass `quest test --tier pr`.

## Required

- [Build native-Rattle antt-session and parallel scheduler: antt-project.json, mounts, and pool execution](/quest/m4/zero-rust/native-antt-session-and-scheduler.md) - provides the `--no-cache` parallel session oracle that `antt-cache` must match 100%

## Related

- [Build native-Rattle antt-diagnostics and antt-ide: report wording, fillings, info, and tokens](/quest/m4/zero-rust/native-antt-diagnostics-and-ide.md) - reports cached/rechecked status in `antt report`

## Hosts

- linux
- x86_64 - proves `//compiler/antt-cache/...` and runs warm-cache vs `--no-cache` and incremental-edit oracles
