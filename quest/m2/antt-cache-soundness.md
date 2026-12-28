# [M] Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)

## Goal

Eliminate the open `F` (false-statement) cache soundness bugs documented in [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md#L18-L25) (`C93`, `C104`, `C117`, `C125`) with automated regression tests, so warm-cache and incremental AnTT/Rattle proving fails closed against stale steps, concurrent writes, truncated hashes, and unlisted pass-through axioms.

Non-goals: modifying AnTT's core type theory or closing elaborator-layer `F` bugs (owned by [`/quest/m2/antt-elaborator-axiom-soundness.md`](/quest/m2/antt-elaborator-axiom-soundness.md)).

## Plan

AnTT's own overview identifies the cache as its weakest part (>50% of recorded false statements passed through cache/interface handling).

- **`C93` (atomic artifacts, concurrent step guards, full hashes):**
  - Write all `.oantt`, interface, and record files to a sibling temporary file and atomically rename into place, preventing readers from observing partially overwritten files.
  - Use full collision-resistant digest hex for step output naming instead of truncating to the last 32 bytes.
  - Detect and refuse overlapping concurrent runs targeting the same step/cache folder (via lockfile or exclusive staging) and reject stale step records whose source/axiom hashes disagree with current inputs.
- **`C125` (failed rename fail-closed):**
  - Refuse the check with an explicit error whenever old step artifacts cannot be moved aside instead of continuing with fallback resolution. Reference implementations: [`anthropics/rattle#1440`](https://github.com/anthropics/rattle/pull/1440) and `openrattleorg/rattle` / `rattle-foundation/rattle` (`FORK-CHANGES.yaml` `C125` entries); record Apache-2.0 provenance if ported.
- **`C104` (pass-through dependency axioms):**
  - Ensure `antt check` (including checks of `src` or sub-folders) and host sessions traverse and report axioms from dependency modules re-exported/passed through whole, even when not directly referenced. Reference implementation: `openrattleorg/rattle` / `rattle-foundation/rattle` (`C104` whole-module pass-through tracking in `antt-elab`); record Apache-2.0 provenance if ported.
- **`C117` (deterministic plugin fallback cycle cutting):**
  - Make cycle detection and cutoff order in host plugin fallback paths canonical (independent of traversal/hash order) so an axiom over a plugin fallback cannot change meaning across runs.
- **Verification:**
  - Add reproducing unit/integration regression tests in `antt/crates/antt-elab` covering each of `C93`, `C104`, `C117`, and `C125`.
  - Verify `antt/lib`, `antt/port`, `rattle/logic`, and `rattle/bootstrap/check-static.sh` pass cleanly, and update [`antt/docs/soundness-record.md`](/antt/docs/soundness-record.md) and [`antt/docs/overview.md`](/antt/docs/overview.md) to mark the closed rows.

## Hosts

- linux
- x86_64
- aarch64
