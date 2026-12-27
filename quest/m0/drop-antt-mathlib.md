# [S] Drop antt/mathlib to shrink the working tree

## Goal

Remove [`antt/mathlib/`](/antt/mathlib) (389 MB, ~48% of the 804 MB working tree) in a dedicated commit on `main` while preserving `3237c1496` git ancestry intact, so clones, worktrees, and agent indexing drop nearly in half without breaking any AnTT or Rattle build or test.

Non-goals: rewriting git history (`git filter-repo`), removing `antt/lib/`, `antt/port/`, or `x86-model/` (which Rattle's logic and bootstrap depend on).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ drop `antt/mathlib/` in a normal commit preserving `3237c1496` ancestry (rejected: keeping the 389 MB Lean Mathlib / GRH demo as a benchmark).

- Delete `antt/mathlib/` completely.
- Update documentation and skill references in [`README.md`](/README.md), [`NOTICE`](/NOTICE), [`skills/antt/SKILL.md`](/skills/antt/SKILL.md), [`antt/README.md`](/antt/README.md), [`antt/docs/overview.md`](/antt/docs/overview.md), [`antt/docs/layout.md`](/antt/docs/layout.md), [`antt/port/collections/README.md`](/antt/port/collections/README.md), and [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md) to note that `antt/mathlib` was removed in `kixel-ai/rattle` (still available in commit `3237c1496`) and remove broken pointers to `mathlib/GUIDE.md`, `mathlib/tools/find.py`, and `antt/mathlib/NOTICE.md`.
- Verify no build script or test depends on `antt/mathlib/` (`antt/devloop.sh`, `antt/crates/antt/tests/project_gate.rs`, and `antt/crates/antt/tests/descent_second_reading/main.rs` already exclude `mathlib/`, and `rattle/bootstrap/mounts/generate.sh` only matches `mathlib` in a regex).
- Run `cargo test --release` for `antt` (`front_page`, `project_gate`), `antt-appendvec`, and `antt-judge`, plus `rattle/bootstrap/check-static.sh`, to confirm everything passes cleanly.

## Hosts

- linux
- x86_64
- aarch64
