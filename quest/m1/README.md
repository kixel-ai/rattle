# Proving, CLI, and AnTT cache speed

## Goal

Accelerate Rattle proving, crate planning, MIR encoding/interpretation, and AnTT elaboration/caching for real CI across `kixel-ai/rattle` and `kixel-ai/rattle2` (`snek`) by selectively landing proven high-ROI speedups from `origin/perf` and profiling/optimizing AnTT's proving hot paths.

Non-goals: merging unverified O3 codegen passes from `origin/perf` (parked in [`/quest/m2/reprove-perf-o3-codegen.md`](/quest/m2/reprove-perf-o3-codegen.md)), or trading away AnTT soundness/cache safety for speed.

## Required

- [Add path-scoped AnTT, bootstrap, and Rattle proof gates to `quest.toml`](/quest/m0/quest-toml-gates.md)
- [Close PR #6 compiler proof debt and verify clean bootstrap](/quest/m0/verify-pr6-compiler-and-bootstrap.md)
