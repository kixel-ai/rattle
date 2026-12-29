# [S] Bound antt-facade verification threads and eliminate write-time RSS doubling

## Goal

Eliminate the ~209-thread OS thread storm in `rattle/compiler/antt-facade` (where `add_stored_interface()` spawns an unbounded OS thread per dependency/crate interface for `look_for_damage()`, ignoring `--threads`) and prevent peak-RSS doubling during final `Interface` encoding/writing in `check.rs` and `proofs.rt`, directly raising safe multi-agent concurrency on `verdict`, `typing`, and large `theorem` actions without weakening fail-closed integrity verification.

Non-goals: redesigning AnTT's kernel or wire container format (tracked in [`/quest/m2/antt-cache-soundness.md`](/quest/m2/antt-cache-soundness.md) PR `#45` and [`/quest/m2/spike-cas-manifest-cache.md`](/quest/m2/spike-cas-manifest-cache.md)), or reducing elaborator term-graph memory (tracked in [`/quest/m2/prover-memory-scaling-and-gat-proofs.md`](/quest/m2/prover-memory-scaling-and-gat-proofs.md) PR `#55`).

## Plan

- **Bound `look_for_damage()` thread spawning ([`rattle/compiler/antt-facade/src/project.rs`](/rattle/compiler/antt-facade/src/project.rs#L210), [`rattle/compiler/antt-facade/src/interface.rs`](/rattle/compiler/antt-facade/src/interface.rs#L303-L311), [`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L193-L220)):**
  - Today every `Project::add_stored_interface()` call spawns an unbounded `std::thread::Builder::new().spawn(...)` allocating a `1 MiB` `SHARE` buffer ([`rattle/compiler/antt-facade/src/shares.rs`](/rattle/compiler/antt-facade/src/shares.rs#L9)), an extra up-to-`1 MiB` temp `Blocks::read` buffer on unaligned reads ([`rattle/compiler/antt-facade/src/interface.rs`](/rattle/compiler/antt-facade/src/interface.rs#L348)), an OS thread stack, and per-thread `bootstrap/image/allocator.rs` free lists. Because [`verdict.rt`](/rattle/compiler/proving/prover/src/verdict.rt#L214), [`layouts.rt`](/rattle/compiler/proving/prover/src/layouts.rt#L162), [`contracts.rt`](/rattle/compiler/proving/prover/src/contracts.rt#L276), and [`assembly.rt`](/rattle/compiler/proving/prover/src/theorem/assembly.rt#L216) loop over all transitive dependencies/crates, a single `//compiler/cli/rattle` `verdict` or `typing` process (209 crates) spawns ~209 concurrent OS threads even on `typing` actions reserving `cpu:2`.
  - Replace per-interface thread spawning with a bounded background pool started in `check::run()` with at most `threads.clamp(1, 4)` workers draining the `interfaces` list concurrently with elaboration (or scanning in bounded batches via `threads::for_each`), preserving full-file xxHash64 verification and fail-closed `was_found_damaged()` handling before accepting any result.
- **Eliminate peak-RSS overlap during final `Interface` write ([`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L344-L354), [`rattle/compiler/antt-facade/src/check.rs`](/rattle/compiler/antt-facade/src/check.rs#L384-L391), [`rattle/compiler/antt-facade/src/interface.rs`](/rattle/compiler/antt-facade/src/interface.rs#L103), [`rattle/compiler/cli/rattle/src/proofs.rt`](/rattle/compiler/cli/rattle/src/proofs.rt#L390-L391)):**
  - Profile `VmHWM` / cgroup `memory.peak` on `//compiler/cli/rattle` (`verdict`), `//compiler/proving/proof-terms` (`theorem`), and `//library/std` (`theorem`) to measure the RSS overlap caused by: (a) `FreedAside` offloading `LibraryChecked`/`Table`/`globals` drops onto background threads while `encode_interface()` allocates a single contiguous `vec![0; start + length + HASH_LENGTH]` copy of all parts, and (b) `proofs.rt:390-391` calling `std::mem::forget(sources)` and `std::mem::forget((bodies, mir, batches, session))` *before* `write_theorem()` encodes and writes the output.
  - Drop heavy elaborator/session state synchronously before encoding (or stream `Interface` output parts without allocating one contiguous `Vec<u8>`) where profiling confirms a meaningful `VmHWM` reduction without regressing wall time; keep `std::mem::forget` only after `write_theorem()` if fast process exit still pays off.
- **Verification:**
  - Run `antt-facade` unit/fault tests (`faults.rs`, `linking.rs` — verifying damaged/truncated block detection still fails closed) and `rattle/bootstrap/check-static.sh` (Linux and macOS).
  - Per `AGENTS.md`: rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`), and confirm `//library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` pass with zero new axioms.
  - Report before/after peak OS thread count (`Threads` in `/proc/<pid>/status`), peak RSS (`VmHWM` / cgroup `memory.peak`), and wall time on `//compiler/cli/rattle` (`verdict`) and `//compiler/proving/proof-terms` (`theorem`).

## Related

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - open PR `#45` also touches `antt-facade` interface/cache checks; coordinate cleanly
- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - open PR `#55` reduces single-process elaborator term memory
- [Bound build-system memory across Bazel, Cargo, bootstrap, and quest.toml](/quest/m1/bound-build-memory.md) - open PR `#62` bounds Bazel/Cargo/bootstrap memory
- [Deduplicate compiler logic proofs and align Bazel prover thread scheduling](/quest/m1/deduplicate-compiler-logic-and-bazel-threads.md) - aligns Bazel `--threads` and `cpu:` reservations

## Hosts

- linux
- x86_64 - rebuilds `rattle/build/rattle` and benchmarks `//compiler/cli/rattle` and `//compiler/proving/proof-terms`
- macos - verifies `rattle/bootstrap/check-static.sh` portability
