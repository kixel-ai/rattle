# [S] Benchmark static AnTT PGO on ARM hosts

## Goal

Run the paired end-to-end benchmark that remains after PR #78, measuring static AnTT PGO on `aarch64-linux` and `aarch64-darwin` before deciding whether to retain the optimization.

Non-goals: checking in per-target `.profdata.gz` blobs (~3.2 MB git bloat and pinned toolchains), enabling PGO by default in `check-static.sh` or local dev loops, or modifying `rattle/bootstrap/image/antt.profdata.gz`.

## Plan

Parked: PR #78 implements the opt-in build mode and its local verification. ARM benchmark hosts are unavailable from the current `azure-x64` session, so this quest now tracks only the external performance measurement.

- **Benchmark gate before landing:**
  - Run paired alternating before/after benchmarks of real `rattle` proving (wall time, CPU time, binary size, and verified LLVM profile consumption) on both `aarch64-linux` and `aarch64-darwin`, isolating the incremental PGO gain beyond PR `#19`'s already-landed ~3% ARMv8 SHA-256 speedup (`cd411644a`).
  - Confirm `ANTT_SOURCE_STAMP` identity matches between the already-verified `PGO=0` and `PGO=1` builds.
  - If incremental end-to-end gain proves negligible, stop and document the measurements rather than shipping dead complexity.
## Closes

- https://github.com/kixel-ai/rattle/issues/41

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - `CARGO_BUILD_JOBS` forwarding and memory guardrails for `build-static.sh`
- [Publish standalone pre-compiled rattle + stdlib GitHub Releases](/quest/m3/standalone-rattle-releases.md) - downstream release pipeline that can opt into `PGO=1` for `aarch64-linux` and `aarch64-darwin`

## Hosts

- linux
- macos - verifies Bash 3 / BSD `train.sh` portability, `check-static.sh`, and `aarch64-darwin` benchmarks
- aarch64 - runs paired before/after proving benchmarks on `aarch64-linux` and `aarch64-darwin`
- x86_64 - verifies `bootstrap-static` and `quest.toml` proof gates
