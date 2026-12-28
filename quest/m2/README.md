# Soundness hardening, prover scaling, agent DX, verified O3, and Linux io_uring

## Goal

Harden AnTT's and the compiler's weakest trust boundaries (open `F` cache/elaborator soundness bugs, contract-pattern & lifetime holes, and deserialization/sandbox/security defects), improve prover RAM scaling, tactics, and agent-first CLI diagnostics, finish triaging `origin/perf` by re-proving (or explicitly dropping) its 3 parked O3 codegen commits, and formally model/expose Linux `io_uring` (`#10`) for high-throughput native x86-64 relays.

Non-goals: rewriting AnTT's proved kernel Lean proof (unpublished upstream), adding Rust-dialect (`.rs`) compatibility features, or adding new axioms to Rattle's logic/stdlib.

## Required

- [Profile AnTT proving bottlenecks and land top cache/elaborator speedups](/quest/m1/antt-proving-hotspots.md)
