# Soundness hardening, prover scaling, agent DX, mir2llvm metadata, quick retirement, and Linux io_uring

## Goal

Harden AnTT's and the compiler's weakest trust boundaries (open `F` cache/elaborator soundness bugs, contract-pattern/lifetime/borrowck holes, syscall models, deserialization/sandbox defects, differential oracles + `recheck.sh KERNEL=both`, and proving or gating the unproved incremental relinker), improve prover RAM scaling, incremental per-function verdicts, native zstd proof interfaces (`--no-cache`), monolithic `antt-elab` compile times, and agent-first AnTT/CLI diagnostics (`#231`), retire `codegen/quick` + `passes/quick-specialize` (~610k lines), migrate non-dialect tests/tools/examples off `#![dialect(Rust)]`, export proved `noalias`/`inbounds`/pre-scalarized MIR metadata for `mir2llvm`, weaken `Ordering::Relaxed` + add direct atomic RMWs, expose typed `seccomp` + `AF_UNIX` `SCM_RIGHTS`, and model Linux `io_uring` (`#10`) at MIR separation-logic level for `mir2llvm`-hosted relays.

Non-goals: re-proving parked unproved `origin/perf` O3 commits, adding Rust-dialect (`.rs`) compatibility features, or adding new axioms to Rattle's logic/stdlib.
