# Soundness hardening, prover scaling, agent DX, mir2llvm metadata, and Linux io_uring

## Goal

Harden AnTT's and the compiler's weakest trust boundaries (open `F` cache/elaborator soundness bugs, contract-pattern & lifetime holes, and deserialization/sandbox/security defects), improve prover RAM scaling, incremental per-function verdicts, tactics, and agent-first CLI diagnostics, export proved `noalias`/`inbounds`/pre-scalarized MIR metadata for `mir2llvm`, weaken `Ordering::Relaxed` + add direct atomic RMWs, lift large-static proving limits, add `conditional_verdict` `asm fn` linking, expose typed `seccomp` + `AF_UNIX` `SCM_RIGHTS`, and model Linux `io_uring` (`#10`) at MIR separation-logic level for `mir2llvm`-hosted relays.

Non-goals: rewriting AnTT's proved kernel Lean proof (unpublished upstream), re-proving parked unproved `origin/perf` O3 commits (dropped under our LLVM-first short-term strategy), adding Rust-dialect (`.rs`) compatibility features, or adding new axioms to Rattle's logic/stdlib.

## Required

- [Profile AnTT proving bottlenecks and land top cache/elaborator speedups](/quest/m1/antt-proving-hotspots.md)
