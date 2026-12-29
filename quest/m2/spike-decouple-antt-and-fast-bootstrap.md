# [M] Spike decoupled AnTT worker and fast 2-stage dev bootstrap

## Goal

Prototype and measure two velocity improvements that leave `rattle/reference/` and the from-scratch stage-1 bootstrap trust model intact: (1) decoupling AnTT from the statically linked `rattle` binary (via a separate `antt-worker` binary or dynamically loaded `libantt` over a coarse binary boundary) so 1-line AnTT edits rebuild in <2 minutes instead of a 45-minute full compiler bootstrap, and (2) adding a memory-bounded 2-stage incremental dev rebuild driver for everyday compiler edits (<10 minutes) while keeping the 5-stage byte-identical `stage4 == stage5` bootstrap for landing gates and intrinsic migrations.

Non-goals: retiring or removing `rattle/reference/` or `rattle/bootstrap/proof/`, weakening `AGENTS.md` landing gates (stage 4 == stage 5 reproducibility and full `//compiler:proved` / `//compiler:verdicts` re-proving on landing), disabling `overflow-checks = true`, or breaking `build-static.sh` / `check-static.sh` portability across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`.

## Plan

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ keep `rattle/reference/` intact for from-scratch stage-1 bootstraps, and run a time-boxed spike to decouple AnTT as a separate worker/dylib plus a fast 2-stage dev rebuild driver (rejected: retiring `rattle/reference/` in favor of prebuilt seed binaries; skipping bootstrap/AnTT-decoupling work).

Decided 2026-12-28 (maintainer, `/quest-plan`): ✅ sequence this spike in `m2` with `## Related` links so open `m1` `steps.sh` PRs (`#21`, `#62`) land first without merge conflicts (rejected: superseding in-flight `m1` PRs).

- **Decoupled AnTT boundary spike ([`/rattle/compiler/antt/src/facade.rt`](/rattle/compiler/antt/src/facade.rt), [`/rattle/compiler/antt-facade/src/`](/rattle/compiler/antt-facade/src/), [`/rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh)):**
  - Evaluate two mechanisms in a throwaway prototype on `library/core` and `library/std`: (a) spawning a standalone `antt-worker` child process communicating over a Unix socket/pipe with coarse-grained serialized bundles, vs. (b) dynamically loading a version-stamped `libantt.so`/`libantt.dylib` built without fat-LTO/PGO during dev.
  - Preserve strict build-id/source-hash verification between `rattle` and the AnTT worker/library so stale AnTT binaries are always refused loudly (matching [`/quest.toml`](/quest.toml)'s `expected_antt` check).
  - Measure: wall time to rebuild and re-prove `//library/core` after a 1-line edit in `antt/crates/antt-elab`, runtime overhead per proof step vs statically linked PGO `image`, and impact on `rattle`'s 142 `extern "Rust"` FFI axioms.
- **Fast 2-stage dev rebuild spike ([`/rattle/bootstrap.sh`](/rattle/bootstrap.sh), [`/rattle/bootstrap/steps.sh`](/rattle/bootstrap/steps.sh), [`/rattle/bootstrap/export-compiler-mir.sh`](/rattle/bootstrap/export-compiler-mir.sh)):**
  - Prototype a memory-bounded dev rebuild command (e.g. `./bootstrap.sh --dev build/rattle` or a small Rust/Rattle build driver replacing `sed`-parsed `BUILD.bazel` logic) that compiles the new compiler directly with an existing compatible `build/rattle` (skipping redundant stages 1/2/3 and fat-LTO/PGO) while keeping `./bootstrap.sh` / `./bootstrap.sh build/rattle` full 5-stage byte-identical verification unchanged for landing gates.
  - Verify `rattle/reference/` and `reference-check` remain untouched and green.
- **Deliverable & follow-up:**
  - Produce a concise measurement report (before/after wall times for 1-line AnTT edit, 1-line compiler edit, proof-step throughput, peak cgroup RSS, and TCB/portability tradeoffs across `x86_64-linux`, `aarch64-linux`, and `aarch64-darwin`) and land the low-risk dev rebuild improvements or file concrete implementation quests with the winning architecture.

## Related

- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` also updates `rattle/bootstrap/steps.sh`
- [Selectively land and re-prove `origin/perf` prover, driver, CLI, and bootstrap speedups](/quest/m1/prover-and-cli-perf.md) - open PR `#21` also updates `rattle/bootstrap/steps.sh`
- [Build the static AnTT library for other backends with a profile](/quest/m1/static-antt-pgo.md) - PGO tuning for `build-static.sh`
- [Spike immutable CAS and manifest store for AnTT cache and Rattle interfaces](/quest/m2/spike-cas-manifest-cache.md) - complementary persistence redesign
- [Spike resident query-driven proving server and unified JSON-RPC surface](/quest/m2/spike-resident-prover-server.md) - complementary multi-crate proving server

## Hosts

- linux
- x86_64 - measures compiler bootstrap, `//library/core`, and `//compiler:proved` turnaround
- macos - verifies `build-static.sh` / `check-static.sh` portability if dylib/worker packaging is prototyped
