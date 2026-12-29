# [S] Add opt-in build-time PGO (PGO=1) to rattle/bootstrap/build-static.sh

## Goal

Add an opt-in, `ANTT_SOURCE_STAMP`-neutral build-time PGO mode (`PGO=1`, defaulting off) to [`rattle/bootstrap/build-static.sh`](/rattle/bootstrap/build-static.sh) after verifying real end-to-end `rattle` proving speedups on `aarch64-linux` and `aarch64-darwin`, while keeping zero checked-in profile blobs, preserving stable-Rust and [`rattle/bootstrap/check-static.sh`](/rattle/bootstrap/check-static.sh) portability across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`, and keeping `overflow-checks = true` and `antt-appendvec` debug assertions intact.

Non-goals: checking in per-target `.profdata.gz` blobs (~3.2 MB git bloat and pinned toolchains), enabling PGO by default in `check-static.sh` or local dev loops, or modifying `rattle/bootstrap/image/antt.profdata.gz`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-import`), moved from `m1` to `m3` 2026-12-29 (maintainer, `/quest-plan`): ✅ add opt-in build-time PGO (`PGO=1`) to `rattle/bootstrap/build-static.sh` with zero checked-in git blobs, working on any stable Rust + `llvm-tools`, and strictly benchmark-gated on `aarch64-linux` and `aarch64-darwin` before landing—sequenced in `m3` alongside standalone multi-arch releases so unbenchmarked PGO plumbing does not contend with `m1` `quest.toml`/`build-static.sh` work (rejected: merging unbenchmarked PGO into `m1`; `[M]` checked-in per-target `.profdata.gz` blobs adding ~3.2 MB git bloat and pinning toolchains; closing `#41`).

- **Stamp-neutral opt-in PGO in [`rattle/bootstrap/build-static.sh`](/rattle/bootstrap/build-static.sh#L1-L54):**
  - Default `PGO` to off so `check-static.sh` and local dev loops stay fast and require no `llvm-tools`.
  - When `PGO=1`:
    - Locate `llvm-profdata` via `${LLVM_PROFDATA:-$(rustc --print target-libdir)/../bin/llvm-profdata}` (matching [`antt/tools/pgo/build.sh`](/antt/tools/pgo/build.sh#L12-L16)) and fail loud if missing or if cross-compiling to a `$target` that cannot run the training binary natively on the build host.
    - Apply `-Cprofile-generate=...` and `-Cprofile-use=... -Cllvm-args=-pgso=false` via a minimal `RUSTC_WRAPPER` (mirroring [`rattle/bootstrap/for-musl.sh`](/rattle/bootstrap/for-musl.sh#L10-L16)) rather than `RUSTFLAGS`, keeping `ANTT_SOURCE_STAMP` identical to non-PGO builds.
    - Preserve `overflow-checks = true` and `package.antt-appendvec.debug-assertions = true` in [`rattle/bootstrap/image/static/Cargo.toml`](/rattle/bootstrap/image/static/Cargo.toml#L22-L26) and forward/respect `CARGO_BUILD_JOBS` per [`/quest/m1/bound-build-memory.md`](/quest/m1/bound-build-memory.md).
- **Portable training via [`antt/tools/pgo/train.sh`](/antt/tools/pgo/train.sh#L1-L44):**
  - Build the instrumented training driver in the static workspace layout (mirroring [`rattle/bootstrap/image/train.sh`](/rattle/bootstrap/image/train.sh#L1-L28) and [`rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh#L218-L233)) and drive it with [`antt/tools/pgo/train.sh`](/antt/tools/pgo/train.sh).
  - Fix macOS Bash 3 / BSD portability issues in [`antt/tools/pgo/train.sh`](/antt/tools/pgo/train.sh#L8-L35) (`declare -A` at line 14 and GNU `realpath -s` at line 8, matching `absolute_path()` in [`rattle/bootstrap/build-static.sh`](/rattle/bootstrap/build-static.sh#L12-L20)) so training works natively on `aarch64-darwin` as well as Linux, and bound training concurrency with `CARGO_BUILD_JOBS`.
- **Benchmark gate before landing:**
  - Run paired alternating before/after benchmarks of real `rattle` proving (wall time, CPU time, binary size, and verified LLVM profile consumption) on both `aarch64-linux` and `aarch64-darwin`, isolating the incremental PGO gain beyond PR `#19`'s already-landed ~3% ARMv8 SHA-256 speedup (`cd411644a`).
  - Confirm `ANTT_SOURCE_STAMP` identity matches between `PGO=0` and `PGO=1` builds.
  - If incremental end-to-end gain proves negligible, stop and document the measurements rather than shipping dead complexity.
- **Documentation & verification:**
  - Document `PGO=1`, `LLVM_PROFDATA`, and its non-reproducibility trade-off in [`rattle/bootstrap/README.md`](/rattle/bootstrap/README.md#L44-L100).
  - Verify `bootstrap-static` (`CARGO_BUILD_JOBS=1 rattle/bootstrap/check-static.sh`) passes across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin` (testing both default and `PGO=1`), and verify `quest.toml` gates (`reference-check`, `rattle-proofs`) stay green on `x86_64-linux`.

## Closes

- [#41](https://github.com/kixel-ai/rattle/issues/41)

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - `CARGO_BUILD_JOBS` forwarding and memory guardrails for `build-static.sh`
- [Publish standalone pre-compiled rattle + stdlib GitHub Releases](/quest/m3/standalone-rattle-releases.md) - downstream release pipeline that can opt into `PGO=1` for `aarch64-linux` and `aarch64-darwin`

## Hosts

- linux
- macos - verifies Bash 3 / BSD `train.sh` portability, `check-static.sh`, and `aarch64-darwin` benchmarks
- aarch64 - runs paired before/after proving benchmarks on `aarch64-linux` and `aarch64-darwin`
- x86_64 - verifies `bootstrap-static` and `quest.toml` proof gates
