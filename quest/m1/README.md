# Proving, CLI, and AnTT cache speed

## Goal

Accelerate Rattle proving, crate planning, MIR encoding/interpretation, and AnTT elaboration/caching for real CI across `kixel-ai/rattle` and `kixel-ai/rattle2` (`snek`) by selectively landing proven high-ROI speedups from `origin/perf`, profiling/optimizing AnTT's proving hot paths, and porting verified community AnTT speedups ([`anthropics/rattle#105`](https://github.com/anthropics/rattle/pull/105), [`anthropics/rattle#98`](https://github.com/anthropics/rattle/pull/98), `openrattleorg/rattle#488`).

Non-goals: merging unverified O3 codegen passes from `origin/perf` (parked in [`/quest/m2/reprove-perf-o3-codegen.md`](/quest/m2/reprove-perf-o3-codegen.md)), or trading away AnTT soundness/cache safety for speed.
