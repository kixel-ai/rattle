# [S] Drop antt/mathlib to shrink the working tree

## Goal

Remove [`antt/mathlib/`](/antt/mathlib) (389 MB, ~48% of the 804 MB working tree) in a dedicated commit on `main` while preserving `3237c1496` git ancestry intact, so clones, worktrees, and agent indexing drop nearly in half without breaking any AnTT or Rattle build or test.

Non-goals: rewriting git history (`git filter-repo`), removing `antt/lib/`, `antt/port/`, or `x86-model/` (which Rattle's logic and bootstrap depend on).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ drop `antt/mathlib/` in a normal commit preserving `3237c1496` ancestry (rejected: keeping the 389 MB Lean Mathlib / GRH demo as a benchmark).

- Delete `antt/mathlib/` completely.
- Update documentation references in [`README.md`](/README.md), [`antt/README.md`](/antt/README.md), and [`antt/docs/overview.md`](/antt/docs/overview.md) to note that `antt/mathlib` was removed in `kixel-ai/rattle` (still available in commit `3237c1496`).
- Verify no build script or test depends on `antt/mathlib/` (`antt/devloop.sh`, `antt/crates/antt/tests/project_gate.rs`, and `antt/crates/antt/tests/descent_second_reading/main.rs` already exclude `mathlib/`, and `rattle/bootstrap/mounts/generate.sh` only matches `mathlib` in a regex).
- Run `cargo test --release` for `antt` (`front_page`, `project_gate`), `antt-appendvec`, and `antt-judge`, plus `rattle/bootstrap/check-static.sh`, to confirm everything passes cleanly.

## Hosts

- linux
- x86_64
- aarch64
