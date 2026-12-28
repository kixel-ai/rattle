# [M] Add incremental per-function verdict caching for edited crates

## Goal

Cache verified per-function proof certificates and verdicts keyed by each function's canonical MIR body, compiler/logic digest, and transitive dependency contract hashes so editing a single function body in a large crate (`kuic_connection`, `kodecs_h264`, `rattle/library/std`, compiler crates) re-proves only the modified function and callers whose dependency contracts changed—turning multi-minute edit-prove loops into seconds without weakening soundness.

Non-goals: weakening AnTT cache validation or bypassing soundness checks (strictly gated on closing open `F`-class cache and elaborator soundness bugs first), or duplicating `openrattleorg#721`'s unchanged-source reload skip tracked in [`/quest/m2/prover-memory-scaling-and-gat-proofs.md`](/quest/m2/prover-memory-scaling-and-gat-proofs.md).

## Plan

Decided 2026-12-27 (maintainer, `/quest-plan`): ✅ add sound per-function incremental verdict caching in `m2` strictly after AnTT's open cache and elaborator `F`-class soundness bugs are closed so caching can never accept a stale or forged proof.

- **Sound cache-key specification (`rattle/compiler/proving/{prover,statements,proof-terms}/`, `rattle/compiler/cli/rattle/`):**
  - Define a canonical, deterministic per-function cache key combining:
    1. Compiler + AnTT + stated `rattle/logic` digest (invalidates automatically on any compiler/AnTT/logic rebuild).
    2. Full target/limits/processor compilation config (`CompilationConfig`, `uses_avx512`, `pointer_width`).
    3. Canonical encoded MIR body and own contract/spec of the function, the exact elaborated contract/interface hashes of every callee, impl, and hand-authored `proofs/`/`specs/` item referenced by the function, the **initial value (and type/mutability) of every static and constant** reached by the function's proof (since MIR bodies name statics only by `StaticPointer(ItemId)` in [`rattle/compiler/mir/src/rvalue.rt:105`](/rattle/compiler/mir/src/rvalue.rt#L105) while proofs read their values under `rattle/compiler/proving/proof-terms/src/callees/statics/`), and the **full transitive definition** (fields, variants, `repr`/layout, and invariants) of every type referenced by the function's MIR or proof.
  - Ensure any change to a callee's contract, static/constant initializer, type definition or invariant, macro expansion, or `Invariants.antt` / `Answers.antt` input invalidates every dependent function key while leaving unrelated functions in the same crate untouched.
- **Per-function step staging & fail-closed verification (`rattle/compiler/proving/prover/`, `antt/crates/antt-elab/`):**
  - Partition crate theorem checking into independently cacheable per-function proof units plus a lightweight crate-level assembly check that verifies every cached unit's digest against the current crate's stated contracts and axioms before emitting the crate verdict.
  - Fail closed on any hash mismatch, missing/corrupt cache artifact, concurrent writer conflict, or unexpected axiom—falling back to clean re-proving or explicit refusal rather than reusing a partial result.
- **Verification & benchmarks:**
  - Add adversarial invalidation tests: changing a callee's `ensures` clause, mutating a `static` element value (e.g. `static TABLE: [u8; 2] = [7, 9]` -> `[8, 9]` read by a proved function), changing a referenced struct/enum definition or `ghost` invariant, changing a hand proof in `proofs/`, changing `--processor` or `CompilationConfig`, and corrupting a cache file must all trigger full re-verification or refusal.
  - Confirm identical crate verdict bytes and axiom lists between cold `--no-cache` runs and warm incremental single-function edits across `rattle/library/std` and a multi-hundred-function test crate.
  - Benchmark cold vs 1-function-edit incremental prove wall-clock time on `rattle/library/std` and a compiler crate.
  - Rebuild `rattle/build/rattle` via `./bootstrap.sh build/rattle` (confirming byte-identical stages 4 and 5 on `x86_64-linux`) and prove `rattle/library/{core,os,access,heap,global,alloc,std}`, `//compiler:proved`, and `//compiler:verdicts` with zero new axioms.

## Required

- [Close open AnTT cache F-class soundness bugs (C93, C104, C117, C125)](/quest/m2/antt-cache-soundness.md) - per-function caching relies on collision-resistant, fail-closed, axiom-complete AnTT cache keys
- [Close open AnTT elaborator F-class soundness bugs (E291, E280, C116, E273)](/quest/m2/antt-elaborator-axiom-soundness.md) - cached function verdicts require deterministic axiom statements and fail-closed module reads

## Related

- [Reduce prover memory footprint and fix GAT/trait-bound proof generation](/quest/m2/prover-memory-scaling-and-gat-proofs.md) - complementary `m2` prover RAM reduction and `openrattleorg#721` unchanged-source MIR diffing

## Hosts

- linux
- x86_64 - rebuilding `rattle/build/rattle`, benchmarking incremental `std`/compiler proving, and running `//compiler:proved` and `//compiler:verdicts` require x86-64 Linux
