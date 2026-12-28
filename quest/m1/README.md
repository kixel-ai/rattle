# Proving, CLI, AnTT speed, and immediate Rust-repo unblocks

## Goal

Accelerate Rattle proving, crate planning, MIR encoding/interpretation, and AnTT elaboration/caching for real CI across `kixel-ai/rattle` and `kixel-ai/rattle2` (`snek`) by selectively landing proven high-ROI speedups from `origin/perf`, profiling/optimizing AnTT's proving hot paths, and porting verified community AnTT speedups ([`anthropics/rattle#105`](https://github.com/anthropics/rattle/pull/105), [`anthropics/rattle#98`](https://github.com/anthropics/rattle/pull/98), `openrattleorg/rattle#488`), while landing immediate additive unblocks for `moq`, `kodecs`, and `klaw` (Linux QUIC/TCP sockopts, `sched_setaffinity`, `AF_NETLINK`, `SO_ATTACH_REUSEPORT_CBPF`, seeded `BuildHasher` & fallible collections, and codec/crypto SIMD + `zeroize_bytes` MIR ops).

Non-goals: merging unverified O3 codegen passes from `origin/perf` (explicitly dropped under our LLVM-first short-term backend strategy), or trading away AnTT soundness/cache safety for speed.
