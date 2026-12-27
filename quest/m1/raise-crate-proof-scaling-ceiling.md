# [M] Raise or decompose AnTT's ~3,000-function crate proof ceiling

## Goal

Eliminate the ~3,000-function crate proof scaling ceiling documented in [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L528) so medium and large Rattle crates (5,000+ generated functions, such as sans-IO `moq-net` or `kuic`) prove directly without artificial crate fragmentation, while preserving AnTT soundness and cache determinism.

Non-goals: weakening proof obligations, skipping whole-crate link/verdict checks, or subsuming general AnTT cache/elaborator hotspot profiling (owned by [`/quest/m1/antt-proving-hotspots.md`](/quest/m1/antt-proving-hotspots.md)).

## Plan

Decided 2026-12-27 (maintainer, `/quest-import` for [`kixel-ai/rattle#12`](https://github.com/kixel-ai/rattle/issues/12)): ✅ plan `#12` as a dedicated `[M]` quest in `m1` (sibling to `/quest/m1/antt-proving-hotspots.md`; rejected: folding `#12` into `antt-proving-hotspots.md`; closing `#12` to keep fragmenting large crates).

- **Diagnose superlinear crate scaling:**
  - Build a synthetic benchmark crate (1,000 -> 3,000 -> 6,000 generated functions) and profile where AnTT step counts and wall time grow superlinearly during whole-crate proving (e.g., `Rattle.<crate>.crate` declaration/theorem assembly in `rattle/compiler/proving/prover/`, `rattle/compiler/antt-facade/`, and `antt/crates/antt-elab/`).
- **Mitigate ceiling soundly:**
  - Expose a sound, explicit AnTT step-budget option through `rattle/compiler/cli/rattle` -> `rattle/compiler/antt-facade` -> `antt-elab` (ensuring step-limit changes cannot silently alter elaborated axiom statements per `C116`, and documenting any cache-key interaction).
  - Decompose whole-crate theorem elaboration / proof checking per module or strongly connected component (SCC) where possible—or fix the superlinear crate-level term/context blowup directly—so step count scales closer to linearly with function count instead of exhausting the budget at ~3,000 functions.
  - Update [`rattle/docs/REFERENCE.md`](/rattle/docs/REFERENCE.md#L528) to reflect the new scaling behavior and option.
- **Verification & bootstrap:**
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`).
  - Run `cargo test --release` across `antt-appendvec`, `antt-judge`, `antt-elab`, and `antt-facade`, plus `rattle/bootstrap/check-static.sh`.
  - Re-prove `library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms or unproved modules.
  - Verify the synthetic 5,000+-function benchmark crate proves cleanly with before/after step counts, wall time, and peak RSS recorded in PR `## Validation`.

## Closes

- https://github.com/kixel-ai/rattle/issues/12

## Related

- [Profile AnTT proving bottlenecks and land top cache/elaborator speedups](/quest/m1/antt-proving-hotspots.md) - complementary AnTT hotspot profiling quest

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, running `//compiler:proved`, and benchmarking 5,000+-function crate proofs require x86-64 Linux
