# Fast iteration, mechanical verification gates, active soundness fixes, and immediate downstream unblocks

## Goal

Keep edit-to-proof iteration fast, fail-closed, and OOM-free across `kixel-ai/rattle` and `kixel-ai/rattle2` (`snek`): harden merge-queue O3 gating, shared Bazel/compiler caches, cgroup memory bounds, NixOS/Bazel portability, `quest.toml` gates, and AnTT profile assertions; close active fail-open TCB breaches (such as `Kind::ProvedMir` axiom stripping and nested FFI `bool`); and unblock `moq`, `kodecs`, `klaw`, and `rattle2` with 32-bit proofs, Linux QUIC/TCP sockopts, fallible/linear collections, and codec/crypto SIMD + `zeroize_bytes` MIR ops.

Non-goals: merging unverified O3 codegen passes from `origin/perf` (dropped under our LLVM-first short-term backend strategy), or trading away AnTT soundness/cache safety for speed.
