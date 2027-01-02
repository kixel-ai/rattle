# [M] Stream interned proof-term DAGs directly across the Rattle-AnTT boundary

## Goal

Eliminate the triple-copy proof-term explosion between Rattle's prover and AnTT: today `proof-terms/src/terms/export.rt` expands already-interned `Exprs` into gigabyte unshared boxed `antt::Term` trees ([`rattle/compiler/antt/src/term.rt:19-74`](/rattle/compiler/antt/src/term.rt#L19-L74)), [`rattle/compiler/antt/src/send.rt:360-452`](/rattle/compiler/antt/src/send.rt#L360-L452) walks every tree node making **one `extern "Rust"` FFI call per node** into [`rattle/compiler/antt-facade/src/packer.rs:113-271`](/rattle/compiler/antt-facade/src/packer.rs#L113-L271), `Packer` serializes each node's spelling into a `Vec<u8>` and hashes it in `by_spelling: HashMap<Box<[u8]>, usize>` solely to re-deduplicate sharing that `Exprs` already had, and `replay.rs` unpacks `Packed` a third time into AnTT's AST. Stream compact, already-interned DAG buffers directly across the boundary in batched slices so proof-term transfer approaches memory-bandwidth speed with zero gigabyte tree expansion and zero per-node FFI calls.

Hardware-limit target: cut Rattle→AnTT proof-term FFI calls from **O(|expanded tree|) (~10⁷–10⁸ calls/crate) to O(1) batched calls per module**, eliminate gigabyte unshared `antt::Term` heap allocation and `Packer::by_spelling` re-hashing, and materially cut `//compiler/proving/proof-terms` (`proof_megabytes = 19000`), `//compiler/backend/codegen/optimizing/passes/simplify` (`16000`), and `//library/{core,std}` theorem peak RSS and CPU time — verified with ≥5 alternating A/B `quest gate` trials keeping only measured gains.

Non-goals: duplicating `cykaan/rattle-tr`'s boxed term-path & contract-description deduplication inside Rattle (owned by [`/quest/m2/prover-memory-scaling-and-gat-proofs.md`](/quest/m2/prover-memory-scaling-and-gat-proofs.md), PR `#55`), replacing the Rust AnTT facade with native-Rattle AnTT (long-term `m4` track in [PR `#247`](https://github.com/kixel-ai/rattle/pull/247), which directly benefits from Rattle already emitting compact DAGs), or adding new `extern "Rust"` axioms beyond replacing per-node FFI entrypoints with a leaner batched entrypoint (net reduction in `facade.rt` FFI surface).

## Plan

Decided 2027-01-01 (maintainer, `/quest-plan` root-cause physics audit): ✅ eliminate the interned-DAG → unshared-tree → per-node-FFI → spelling-HashMap → replay triple copy across `proof-terms`/`compiler/antt`/`antt-facade` (rejected: leaving gigabyte tree materialization and per-node FFI overhead intact behind Bazel memory overrides).

- **Step 0 — Profiled baseline & repeatable harness:**
  - Profile `rattle theorem` on `//library/core`, `//compiler/proving/proof-terms`, and `//compiler/backend/codegen/optimizing/passes/simplify` (`perf record` + cgroup `memory.peak` + internal phase timings) to measure exact CPU time, allocation count, FFI call count, and peak RSS spent in: (a) `proof-terms/src/terms/export.rt` (`Exprs` → `antt::Term`), (b) `send.rt` + `Packer` (`by_spelling` hashing & `Packed` storage), and (c) `replay.rs` into AnTT `build` AST.
  - Freeze a repeatable benchmark harness emitting wall time, CPU-seconds, peak RSS, node count, and byte-identical theorem outputs across ≥5 alternating A/B `quest gate` trials.
- **1. Compact interned DAG representation in [`rattle/compiler/antt/`](/rattle/compiler/antt/src/term.rt) & [`rattle/compiler/proving/proof-terms/src/terms/export.rt`](/rattle/compiler/proving/proof-terms/src/terms/export.rt):**
  - Replace unshared `Box<Term>` tree expansion with a flat, interned DAG node table (`Vec<Node>` + flat string/name/child-index pools) emitted directly from `proof-terms`'s `Exprs` (and other prover term emitters) without expanding shared sub-DAGs into trees.
  - Preserve deterministic node ordering, source location attribution (`Locations`), and identical AnTT surface semantics.
- **2. Batched zero-rehash boundary transfer into [`rattle/compiler/antt-facade/src/packer.rs`](/rattle/compiler/antt-facade/src/packer.rs) & `replay.rs`:**
  - Replace the ~25 per-node `Packer::*` FFI calls in [`send.rt:360-452`](/rattle/compiler/antt/src/send.rt#L360-L452) and [`packer.rs:113-228`](/rattle/compiler/antt-facade/src/packer.rs#L113-L228) with a single batched slice transfer of the flat DAG buffer (and interned string/symbol table), shrinking the `extern "Rust"` FFI surface instead of growing it.
  - Eliminate `by_spelling: HashMap<Box<[u8]>, usize>` re-serialization/re-hashing on already-interned DAG buffers, and lower directly from the compact DAG into AnTT's `build` AST without an intermediate `Packed` decode/re-encode pass (preserving fail-closed bounds checks on node/child/string indices per [PR `#129`](https://github.com/kixel-ai/rattle/pull/129)).
- **3. Parallel per-module/per-piece DAG construction:**
  - Once DAG export is flat and allocation-light, evaluate parallelizing independent function/piece DAG emission across prover worker threads where Step 0 shows single-threaded export on the critical path.
- **Crutch-retirement triggers:**
  - Re-measure `proof-terms` (`19000` MiB) and `simplify` (`16000` MiB) peak RSS; lower their `proof_megabytes` overrides in `BUILD.bazel` to reflect measured post-change peak RSS.
- **Verification:**
  - Assert bit-for-bit identical elaborated AnTT core terms, verdicts, and axiom lists on `//library/{core..std}`, `//compiler:proved`, and `//compiler:verdicts`.
  - Coordinate cleanly with [PR `#55`](https://github.com/kixel-ai/rattle/pull/55) (`prover-memory-scaling-and-gat-proofs`) and [PR `#129`](https://github.com/kixel-ai/rattle/pull/129) (`antt-facade-and-host-isolation`).
  - Run pre-change seeded 5-stage `./bootstrap.sh <seed>` (`stage4 == stage5`), `rattle/bootstrap/check-static.sh` (Linux and macOS), and `quest test --tier gate` with zero new axioms.

## Related

- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - complementary PR `#55` shrinking prover term paths and deduplicating generated contracts inside Rattle
- [Make the boundary between Rattle and AnTT safe and isolated](/quest/m2/antt-facade-and-host-isolation.md) - sibling PR `#129` hardening `antt-facade` FFI boundaries
- [Eliminate O(N²) proof-interface re-export, theorem copy, O(L²) mounts, and 27 GiB verdict RAM](/quest/m2/eliminate-quadratic-proof-interfaces-and-verdict-ram.md) - sibling `m2` quest attacking post-elaboration interface and `verdict` RAM bloat
- [PR #247](https://github.com/kixel-ai/rattle/pull/247) - long-term `m4/zero-rust/` native-Rattle AnTT epic, which directly consumes flat interned DAGs once Rust `antt-facade` is retired

## Hosts

- linux
- x86_64 - profiles `proof-terms`/`simplify`/`core` theorem RSS & CPU, runs 5-stage `./bootstrap.sh <seed>` (`stage4 == stage5`), and runs `quest test --tier gate`
- macos - verifies `rattle/bootstrap/check-static.sh` across `antt-facade` changes
