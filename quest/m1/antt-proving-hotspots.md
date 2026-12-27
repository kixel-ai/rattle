# [M] Profile AnTT proving bottlenecks and land top cache/elaborator speedups

## Goal

Profile AnTT elaboration, tactics, kernel evaluation, and declaration-cache I/O on real Rattle workloads (`library/core..std` and representative `rattle2` crates) and land the top 1–3 measured, self-contained AnTT performance wins (targeting >=20% wall-clock or CPU-time reduction on cold or warm proving) with zero soundness regressions.

Non-goals: relaxing AnTT kernel checks, disabling `overflow-checks = true`, or weakening cache invalidation keys for speed.

## Plan

Aligned with `rattle2/VISION.md` ("Fix compiler/cache speed for real CI"):

- **Profile first:**
  - Capture reproducible CPU, allocation, and cache-I/O profiles on both `x86_64-linux` and `aarch64-linux`: profile `antt` directly on `antt/lib`, `antt/port/seplogic`, and `rattle/logic`, and profile a `rattle` binary rebuilt with the changed AnTT (`./bootstrap.sh build/rattle` on `x86_64-linux` / `mir2llvm` + `build-static.sh` on `aarch64-linux`) proving `rattle/library/{core,alloc,std}` (which are Rattle crates checked through `rattle`'s linked AnTT rather than standalone `antt-project.json` projects) plus representative `rattle2` crates where available.
  - Break down time spent in parsing/loading, `.oantt` cache deserialization/hashing, elaborator/tactics (`antt-refiner`, `antt-tactics`), main kernel (`kernels/judge`), and thread scheduling.
- **Land targeted wins:**
  - Implement the top 1–3 highest-ROI localized optimizations in `antt/crates/` (keeping changes clean and reviewable; split any architectural rewrite into a dedicated follow-up quest).
- **Verification:**
  - Run `cargo test --release` across `antt-appendvec`, `antt-judge`, `antt-elab`, and `antt-facade`, plus `rattle/bootstrap/check-static.sh`.
  - Rebuild `rattle/build/rattle` with the updated AnTT so before/after proving measurements and Bazel proofs actually exercise the new AnTT.
  - Recheck `antt/lib`, `antt/port/seplogic`, and a sample Rattle program verdict (per [`rattle/bootstrap/recheck/README.md`](/rattle/bootstrap/recheck/README.md)) or the emitted `.oantt` cache files with `antt-core` (slow proved kernel) from an empty cache to confirm zero verdict drift.
  - Record before/after wall-clock, CPU-time, and peak RSS numbers in PR `## Validation`.

## Hosts

- linux
- x86_64 - profiles x86-64 proving and verifies Rattle library proofs
- aarch64 - profiles ARM64 proving parity for `azure-arm`
